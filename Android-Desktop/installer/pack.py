"""Pack local build outputs for the offline installer."""
import pathlib
import struct
import sys
from collections import defaultdict, deque

out = bytearray()
for filename in sys.argv[2:]:
    data = pathlib.Path(filename).read_bytes()
    packed = bytearray(struct.pack("<I", len(data)))
    positions = defaultdict(lambda: deque(maxlen=32))
    i = 0
    while i < len(data):
        flag_pos = len(packed)
        packed.append(0)
        for bit in range(8):
            if i >= len(data):
                break
            key = data[i:i+3]
            best_len, best_dist = 0, 0
            for prev in reversed(positions[key]):
                distance = i - prev
                if distance > 65535:
                    break
                length = 0
                while length < 258 and i+length < len(data) and data[prev+length] == data[i+length]:
                    length += 1
                if length > best_len:
                    best_len, best_dist = length, distance
            count = best_len if best_len >= 3 else 1
            if count > 1:
                packed[flag_pos] |= 1 << bit
                packed.extend(struct.pack("<HB", best_dist, count-3))
            else:
                packed.append(data[i])
            for j in range(count):
                positions[data[i+j:i+j+3]].append(i+j)
            i += count
    out.extend(struct.pack("<I", len(packed)))
    out.extend(packed)
pathlib.Path(sys.argv[1]).write_bytes(out)
