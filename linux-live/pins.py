"""Launchpad and Dock share stable application keys, never shell commands."""
import fcntl
import json
import os
from pathlib import Path
from tempfile import NamedTemporaryFile

PATH = Path.home()/".config/biz-dock.json"
TARGET = "application/x-biz-launcher-id"


def files():
    try:
        data = json.loads(PATH.read_text())
        if isinstance(data,list):
            return [k for k in data if isinstance(k,str) and k.startswith("path:")][:10]
    except (OSError,ValueError):
        pass
    return []


def pin_path(p):
    from operations import accessible
    if not accessible(p):
        raise ValueError("Yalnızca ev klasöründeki öğeler eklenebilir")
    key = "path:"+str(p)
    PATH.parent.mkdir(parents=True,exist_ok=True)
    with PATH.with_suffix(".lock").open("a") as lock:
        fcntl.flock(lock,fcntl.LOCK_EX)
        data = json.loads(PATH.read_text()) if PATH.exists() else list(DEFAULTS)
        if key in data:
            return
        if len(files())>=10:
            raise ValueError("Dock’ta en fazla 10 belge veya klasör tutabilirsin.")
        data.insert(len(data)-1,key)
        with NamedTemporaryFile("w",dir=PATH.parent,delete=False) as f:
            json.dump(data,f)
        os.replace(f.name,PATH)


DEFAULTS = ("Finder","Launchpad","Safari","TextEdit","Calculator","Notes","Calendar",
            "Clock","Photos","Music","Terminal","Activity Monitor","Settings","trashempty@2x")


def insert(order,item,slot):
    ids = [i for i in order if i!=item]
    ids.insert(max(1,min(len(ids)-1,slot)),item)
    return ids


def preview(order,item,mx,screen,step,remove):
    # dock.rs layout: exclude the dragged tile and open a gap before
    # the first pinned centre to its right. Finder and Trash stay at the ends.
    if item in (order[0],order[-1]):
        return order
    other = [i for i in order if i!=item]
    if remove:
        return other
    left = (screen-(len(other)+1)*step)/2
    slot = next((k for k in range(1,len(other)-1) if mx<left+(k+.5)*step),len(other)-1)
    return insert(other,item,slot)


class Pins:
    def __init__(self,apps,defaults,path=PATH):
        self.keys = [a[0] for a in apps]
        self.defaults = list(defaults)
        self.path = path
        self.fixed = (defaults[0],defaults[-1])

    def read(self):
        try:
            data = json.loads(self.path.read_text())
            if not isinstance(data,list):
                raise ValueError()
        except (OSError,ValueError):
            return self.defaults.copy()
        first,last = self.fixed
        result = [first]
        for key in data:
            if key in self.keys:
                i = self.keys.index(key)
                if i!=last and i not in result:
                    result.append(i)
        return result+[last]

    def change(self,i,keep,slot=None):
        def edit(ids):
            if i in self.fixed or not 0<=i<len(self.keys):
                return ids
            if not keep:
                return [v for v in ids if v!=i]
            if slot is None and i in ids:
                return ids
            return insert(ids,i,len(ids)-1 if slot is None else slot)
        return self.save(edit)

    def save(self,edit):
        self.path.parent.mkdir(parents=True,exist_ok=True)
        with self.path.with_suffix(".lock").open("a") as lock:
            fcntl.flock(lock,fcntl.LOCK_EX)
            ids = edit(self.read())
            keys = [self.keys[i] for i in ids]
            if self.path==PATH:
                keys[-1:-1] = [k for k in files() if k not in self.keys]
            with NamedTemporaryFile("w",dir=self.path.parent,delete=False) as f:
                json.dump(keys,f)
            os.replace(f.name,self.path)
        return ids
