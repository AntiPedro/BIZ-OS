"""Explicit, short-lived speech and text requests. No default service or disk cache."""
import http.client
import io
import json
import os
import secrets
import selectors
import subprocess
import time
from urllib.parse import urlsplit
import wave


def service(url):
    dest = urlsplit(url.strip())
    if not dest.hostname or dest.username is not None or dest.query or dest.fragment:
        raise ValueError("Geçerli bir hizmet adresi girin.")
    if dest.scheme!="https" and not (dest.scheme=="http" and dest.hostname in ("127.0.0.1","::1","localhost")):
        raise ValueError("Uzak hizmetler için HTTPS gerekiyor.")
    return dest


def request(config,path,body,mime):
    url,key,model,speech = config
    dest = service(url)
    transport = http.client.HTTPSConnection if dest.scheme=="https" else http.client.HTTPConnection
    client = transport(dest.hostname,dest.port,timeout=20)
    headers = {"Content-Type":mime}
    if key:
        headers["Authorization"] = "Bearer "+key
    try:
        client.request("POST",dest.path.rstrip("/")+"/"+path,body,headers)
        response = client.getresponse()
        if response.status!=200:
            raise ValueError(f"Hizmet yanıtı {response.status}. Adres, anahtar ve modeli kontrol et.")
        data = response.read(262145)
        if len(data)>262144:
            raise ValueError("Hizmet yanıtı çok uzun.")
        return json.loads(data)
    finally:
        client.close()


def chat(config,messages):
    if not config[2]:
        raise ValueError("Sohbet modeli belirtilmedi.")
    data = {"model":config[2],"messages":messages[-11:],"stream":False}
    result = request(config,"chat/completions",json.dumps(data).encode(),"application/json")
    reply = result["choices"][0]["message"]["content"]
    if not isinstance(reply,str) or not reply.strip():
        raise ValueError("Boş yanıt.")
    return reply.strip()[:4000]


def listen(stop):
    from sound import read
    devices,name = read("source")
    if name not in devices or devices[name].muted:
        raise ValueError("Etkin mikrofon yok. Ses ayarlarını kontrol et.")
    proc = subprocess.Popen(["parec","--device="+name,"--raw","--format=s16le","--rate=16000",
                             "--channels=1","--latency-msec=60"],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL)
    raw = bytearray()
    try:
        with selectors.DefaultSelector() as events:
            events.register(proc.stdout,selectors.EVENT_READ)
            deadline = time.monotonic()+8
            while not stop.is_set() and time.monotonic()<deadline and len(raw)<256000:
                if events.select(.1):
                    chunk = os.read(proc.stdout.fileno(),4096)
                    if not chunk:
                        break
                    raw.extend(chunk)
    finally:
        proc.stdout.close()
        proc.terminate()
        try:
            proc.wait(timeout=1)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
    if len(raw)<6400:
        raise ValueError("Yeterli ses alınamadı.")
    out = io.BytesIO()
    with wave.open(out,"wb") as wav:
        wav.setnchannels(1)
        wav.setframerate(16000)
        wav.setsampwidth(2)
        wav.writeframes(raw[:256000])
    return out.getvalue()


def transcribe(config,recording):
    boundary = secrets.token_hex(16)
    body = b""
    for key,value in (("model",config[3]),("language","tr")):
        body += (f'--{boundary}\r\nContent-Disposition: form-data; name="{key}"\r\n\r\n{value}\r\n').encode()
    body += (f'--{boundary}\r\nContent-Disposition: form-data; name="file"; filename="voice.wav"\r\n'
             'Content-Type: audio/wav\r\n\r\n').encode()+recording+f"\r\n--{boundary}--\r\n".encode()
    data = request(config,"audio/transcriptions",body,"multipart/form-data; boundary="+boundary)
    if not isinstance(data["text"],str) or not data["text"].strip():
        raise ValueError("Konuşma algılanmadı.")
    return data["text"].strip()[:1000]


def speak(text):
    # Pass only plain text on stdin, never as command-line options.
    result = subprocess.run(["espeak-ng","-v","tr","-s","158","--stdin","--stdout"],
                            input=text[:320].encode(),capture_output=True,timeout=6,check=True)
    subprocess.run(["paplay"],input=result.stdout,timeout=42,check=True)
