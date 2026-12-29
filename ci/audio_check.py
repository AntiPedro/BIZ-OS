import wave
import array
import sys
import random

if sys.argv[1:] == ["generate"]:
    with wave.open("build/noise.wav", "wb") as fixture:
        fixture.setparams((1, 1, 8000, 0, "NONE", "not compressed"))
        fixture.writeframes(random.Random(815).randbytes(3200))
    with open("build/clip.y4m", "wb") as movie:
        movie.write(b"YUV4MPEG2 W16 H16 F4:1 Ip C420jpeg\n")
        for luma in (32, 192, 128, 64):
            movie.write(b"FRAME\n" + bytes([luma])*256 + bytes([128])*128)
    raise SystemExit(0)

with wave.open("build/pcm.wav" if sys.argv[1:] == ["pcm"] else "build/speaker.wav", "rb") as stream:
    assert stream.getsampwidth() == 2
    readings = array.array("h", stream.readframes(stream.getnframes()))
    if len(readings) == 0 or max(readings)-min(readings) < 100:
        raise AssertionError("No audio waveform")
