import wave
import array
with wave.open("build/speaker.wav", "rb") as stream:
    assert stream.getsampwidth() == 2
    readings = array.array("h", stream.readframes(stream.getnframes()))
    if len(readings) == 0 or max(readings)-min(readings) < 100:
        raise AssertionError("No PC speaker waveform")
