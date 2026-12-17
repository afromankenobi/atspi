"""Inspect the captured headers with libdbus, independently of zbus and atspi."""

import ctypes as c
from collections import Counter
from pathlib import Path

lib = c.CDLL("libdbus-1.so.3")


def binding(name, result, *args):
    fn = getattr(lib, "dbus_message_" + name)
    fn.restype = result
    fn.argtypes = args
    return fn


parse = binding("demarshal", c.c_void_p, c.c_char_p, c.c_int, c.c_void_p)
serial = binding("get_serial", c.c_uint32, c.c_void_p)
interface = binding("get_interface", c.c_char_p, c.c_void_p)
member = binding("get_member", c.c_char_p, c.c_void_p)
signature = binding("get_signature", c.c_char_p, c.c_void_p)
unref = binding("unref", None, c.c_void_p)


def inspect(path):
    counts = Counter()
    for index, line in enumerate(path.read_text("ascii").splitlines(), 1):
        *expected, frame = line.split("\t")
        raw = bytes.fromhex(frame)
        message = parse(raw, len(raw), None)
        if not message:
            raise ValueError(f"{path.name}:{index} failed to demarshal")
        try:
            actual = [str(serial(message)), interface(message).decode(),
                      member(message).decode(), signature(message).decode()]
            if actual != expected:
                raise ValueError(f"{path.name}:{index} read {actual}, expected {expected}")
            counts[actual[-1]] += 1
        finally:
            unref(message)
    print(path.name, dict(counts))


if __name__ == "__main__":
    for filename in ("qt5.tsv", "qt6.tsv", "gtk4.tsv"):
        inspect(Path(__file__).with_name(filename))
