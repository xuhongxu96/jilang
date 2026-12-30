# /// script
# dependencies = ["espeakng-loader", "numpy"]
# ///
"""Makes every media file of this example: no recordings, no neural voices.

  uv run make-media.py        (needs ffmpeg)

Writes narration.m4a with its word timings (narration.json), the music loop,
two sound effects, the looping background clip and the Lottie indicator. The narration is spoken by eSpeak NG, which also
reports when each word starts.
"""
import ctypes, json, re, subprocess, uuid
from pathlib import Path
import espeakng_loader
import numpy as np

HERE = Path(__file__).resolve().parent
RATE = 48000
WORDS_PER_MINUTE = 152

# One sentence per line; the number is the pause after it, in seconds.
SCRIPT = [
    # 1 hook
    ("You type a message, and an AI writes back.", 0.35),
    ("How does it choose each word?", 0.7),
    ("The answer is a design called the transformer.", 0.4),
    ("Let's look inside.", 1.0),
    # 2 tokens
    ("First, the text is cut into small pieces, called tokens.", 0.5),
    ("Each token becomes a list of numbers, called a vector.", 0.5),
    ("Think of it as a point on a map.", 0.35),
    ("Words with similar meanings sit close together.", 0.5),
    ("The model also records each token's position, so word order counts.", 1.0),
    # 3 attention
    ("Now for the big idea: attention.", 0.6),
    ("The cat saw a mouse and chased it.", 0.6),
    ("What does the last word point to?", 0.9),
    ("Attention lets each word look back, and decide which words matter.", 0.5),
    ("Here, the strongest link goes to mouse.", 1.7),
    # 4 query, key, value
    ("To do this, every token makes three new vectors.", 0.45),
    ("The query asks: what am I looking for?", 0.4),
    ("The key answers: this is what I contain.", 0.4),
    ("The value holds the information to pass on.", 0.5),
    ("The better a query matches a key, the more of that value gets through.", 1.0),
    # 5 scores and heads
    ("The matches become percentages, and they always add up to one hundred.", 0.6),
    ("The model runs many of these searches at once.", 0.35),
    ("Each one is called a head.", 0.4),
    ("One may follow grammar, while another follows meaning.", 1.0),
    # 6 blocks
    ("Next, a small neural network works on each token.", 0.4),
    ("Attention plus this network makes one block.", 0.5),
    ("Stack dozens of blocks, and simple links build up into rich patterns.", 1.0),
    # 7 prediction
    ("Finally, the model scores every possible next token.", 0.5),
    ("The sky is blue.", 0.6),
    ("It picks one, adds it to the text, and runs again.", 0.4),
    ("Token by token, an answer appears.", 1.0),
    # 8 recap
    ("So remember: tokens, attention, blocks, prediction.", 0.5),
    ("That is a transformer!", 2.6),
]


class Event(ctypes.Structure):
    _fields_ = [
        ("type", ctypes.c_int),
        ("unique_identifier", ctypes.c_uint),
        ("text_position", ctypes.c_int),
        ("length", ctypes.c_int),
        ("audio_position", ctypes.c_int),
        ("sample", ctypes.c_int),
        ("user_data", ctypes.c_void_p),
        ("id", ctypes.c_char * 8),
    ]


espeak = ctypes.CDLL(espeakng_loader.get_library_path())
VOICE_RATE = espeak.espeak_Initialize(2, 0, str(espeakng_loader.get_data_path()).encode(), 0)
chunks, events = [], []


@ctypes.CFUNCTYPE(ctypes.c_int, ctypes.POINTER(ctypes.c_short), ctypes.c_int, ctypes.POINTER(Event))
def collect(wav, count, event):
    if wav and count > 0:
        chunks.append(np.ctypeslib.as_array(wav, (count,)).copy())
    i = 0
    while event and event[i].type != 0:
        if event[i].type == 1:  # a word starts
            events.append((event[i].text_position - 1, event[i].audio_position))
        i += 1
    return 0


espeak.espeak_SetSynthCallback(collect)
espeak.espeak_SetVoiceByName(b"en-us")
espeak.espeak_SetParameter(1, WORDS_PER_MINUTE, 0)


def speak(text):
    """Samples at RATE, and (word, start ms, end ms) for every word."""
    chunks.clear()
    events.clear()
    data = text.encode()
    espeak.espeak_Synth(data, len(data) + 1, 0, 1, 0, 1, None, None)
    espeak.espeak_Synchronize()
    voice = np.concatenate(chunks) / 32768
    loud = np.flatnonzero(np.abs(voice) > 0.01)
    lead = loud[0]
    voice = voice[lead : loud[-1] + 200]
    length = len(voice) / VOICE_RATE * 1000
    words = [(m.group(), m.start(), m.end()) for m in re.finditer(r"[\w']+", text)]
    # eSpeak joins some short words ("in a"), which then share one event; such
    # words divide the time up to the next event by their number of letters.
    known = [next((ms for position, ms in events if a <= position < b), None) for _, a, b in words]
    known = [None if ms is None else max(0, ms - lead / VOICE_RATE * 1000) for ms in known] + [length]
    known[0] = 0
    starts = []
    for i in range(len(words)):
        if known[i] is not None:
            group = next(k for k in range(i + 1, len(known)) if known[k] is not None)
            letters = np.cumsum([0] + [len(w[0]) for w in words[i:group]])
            starts += list(known[i] + (known[group] - known[i]) * letters[:-1] / letters[-1])
    timed = [(w[0], s, e) for w, s, e in zip(words, starts, starts[1:] + [length])]
    t = np.arange(int(len(voice) * RATE / VOICE_RATE)) * VOICE_RATE / RATE
    return np.interp(t, np.arange(len(voice)), voice), timed


def save(name, samples, *codec):
    samples = np.asarray(samples, "f4")
    channels = 1 if samples.ndim == 1 else samples.shape[1]
    subprocess.run(
        ["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE), "-ac", str(channels),
         "-i", "-", "-map_metadata", "-1", *codec, str(HERE / name)],
        input=samples.tobytes(), check=True,
    )


def stable_id(*parts):
    return str(uuid.uuid5(uuid.NAMESPACE_URL, "/".join(map(str, parts))))


def narration():
    audio, sentences, now = [np.zeros(int(0.5 * RATE))], [], 500.0
    for i, (text, pause) in enumerate(SCRIPT):
        samples, words = speak(text)
        sentences.append({
            "id": stable_id(i, text),
            "text": text,
            "startMs": round(now),
            "endMs": round(now + words[-1][2]),
            "characters": [
                {"id": stable_id(i, k, word), "text": word, "startMs": round(now + a), "endMs": round(now + b), "spoken": True}
                for k, (word, a, b) in enumerate(words)
            ],
            "alignmentStatus": "ready",
        })
        audio += [samples, np.zeros(int(pause * RATE))]
        now += (len(samples) + int(pause * RATE)) / RATE * 1000
    voice = np.concatenate(audio)
    save("narration.m4a", voice / np.abs(voice).max() * 0.7, "-c:a", "aac", "-b:a", "80k")
    project = {
        "schemaVersion": 1,
        "name": "Transformer",
        "language": "English",
        "durationMs": round(len(voice) / RATE * 1000),
        "sentences": sentences,
    }
    (HERE / "narration.json").write_text(json.dumps(project, indent=1) + "\n")
    print(f"narration: {len(voice) / RATE:.1f}s, {len(sentences)} sentences")


def music():
    """Four soft chords under a slow arpeggio; the end runs into the start."""
    beat = 60 / 84
    bar = 4 * beat
    length = int(4 * bar * RATE)
    left, right = np.zeros(length), np.zeros(length)

    def add(freq, at, seconds, gain, pan, attack, decay):
        t = np.arange(int(seconds * RATE)) / RATE
        wave = np.sin(2 * np.pi * freq * t) + 0.25 * np.sin(4 * np.pi * freq * t)
        wave *= gain * np.minimum(1, t / attack) * np.exp(-t / decay) * np.minimum(1, (seconds - t) / 0.3)
        index = (int(at * RATE) + np.arange(len(t))) % length
        left[index] += wave * np.cos((pan + 1) * np.pi / 4)
        right[index] += wave * np.sin((pan + 1) * np.pi / 4)

    hz = lambda midi: 440 * 2 ** ((midi - 69) / 12)
    chords = [(45, 57, 60, 64, 67), (41, 57, 60, 65, 69), (48, 55, 60, 64, 67), (43, 55, 59, 62, 67)]
    for i, (bass, *notes) in enumerate(chords):
        add(hz(bass), i * bar, bar + 0.6, 0.22, 0, 0.12, 6)
        for k, note in enumerate(notes):
            add(hz(note), i * bar, bar + 0.8, 0.07, (k - 1.5) / 2, 0.7, 6)
        for step in range(8):
            note = notes[(0, 2, 1, 3, 2, 0, 3, 1)[step]] + 12
            add(hz(note), i * bar + step * beat / 2, 1.2, 0.06, 0.6 * (-1) ** step, 0.006, 0.35)
    mix = np.stack([left, right], 1)
    save("music.m4a", mix / np.abs(mix).max() * 0.5, "-c:a", "aac", "-b:a", "112k")


def effects():
    t = np.arange(int(0.3 * RATE)) / RATE
    fade = np.minimum(1, t / 0.004) * np.minimum(1, (0.3 - t) / 0.05)
    save("pop.mp3", 0.5 * np.sin(2 * np.pi * (420 * t + 1900 * t * t)) * np.exp(-16 * t) * fade, "-b:a", "96k")
    t = np.arange(int(1.4 * RATE)) / RATE
    chime = sum(np.sin(2 * np.pi * f * np.maximum(0, t - d)) * np.exp(-4 * np.maximum(0, t - d)) * (t >= d)
                for f, d in ((784, 0), (1047, 0.09), (1319, 0.18)))
    save("chime.mp3", 0.2 * chime * np.minimum(1, (1.4 - t) / 0.2), "-b:a", "96k")


def background():
    """Drifting points joined by lines when they come close; loops seamlessly."""
    width, height, fps, seconds = 960, 540, 30, 8
    random = np.random.default_rng(3)
    home = random.uniform((0, 0), (width, height), (46, 2))
    sway = random.uniform(18, 46, (46, 2))
    phase = random.uniform(0, 2 * np.pi, (46, 2))
    turns = random.integers(1, 3, (46, 2))
    ys, xs = np.mgrid[0:height, 0:width]
    base, light = np.array([13, 17, 38]), np.array([124, 140, 255])
    encoder = subprocess.Popen(
        ["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{width}x{height}",
         "-r", str(fps), "-i", "-", "-map_metadata", "-1", "-c:v", "libx264", "-crf", "27", "-preset", "slow",
         "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(HERE / "network.mp4")],
        stdin=subprocess.PIPE,
    )
    for frame in range(fps * seconds):
        points = home + sway * np.sin(2 * np.pi * turns * frame / (fps * seconds) + phase)
        glow = np.zeros((height, width))
        for i, (x, y) in enumerate(points):
            box = np.s_[max(0, int(y) - 9) : int(y) + 10, max(0, int(x) - 9) : int(x) + 10]
            glow[box] += 0.9 * np.exp(-((xs[box] - x) ** 2 + (ys[box] - y) ** 2) / 7)
            for x2, y2 in points[i + 1 :]:
                distance = np.hypot(x2 - x, y2 - y)
                if distance < 130:
                    steps = np.linspace(0, 1, int(distance * 1.5))
                    px = np.clip((x + (x2 - x) * steps).round().astype(int), 0, width - 1)
                    py = np.clip((y + (y2 - y) * steps).round().astype(int), 0, height - 1)
                    glow[py, px] = np.maximum(glow[py, px], 0.45 * (1 - distance / 130))
        image = base + (light - base) * np.clip(glow, 0, 1)[..., None]
        encoder.stdin.write(image.astype("u1").tobytes())
    encoder.stdin.close()
    encoder.wait()


def indicator():
    """Three dots that light up in turn, as a Lottie animation."""
    still = lambda value: {"a": 0, "k": value}
    ease = {"i": {"x": [0.5], "y": [1]}, "o": {"x": [0.5], "y": [0]}}
    layers = []
    for i in range(3):
        at = 6 + 10 * i
        opacity = [{"t": t, "s": [v], **ease} for t, v in ((0, 25), (at, 25), (at + 8, 100), (at + 20, 25), (60, 25))]
        layers.append({
            "ddd": 0, "ind": i + 1, "ty": 4, "nm": f"dot {i + 1}", "sr": 1, "ip": 0, "op": 60, "st": 0, "bm": 0,
            "ks": {"o": {"a": 1, "k": opacity}, "r": still(0), "p": still([40 + 60 * i, 40, 0]), "a": still([0, 0, 0]), "s": still([100, 100, 100])},
            "shapes": [{"ty": "gr", "it": [
                {"ty": "el", "p": still([0, 0]), "s": still([34, 34])},
                {"ty": "fl", "c": still([1, 0.82, 0.4, 1]), "o": still(100)},
                {"ty": "tr", "p": still([0, 0]), "a": still([0, 0]), "s": still([100, 100]), "r": still(0), "o": still(100)},
            ]}],
        })
    lottie = {"v": "5.7.0", "fr": 30, "ip": 0, "op": 60, "w": 200, "h": 80, "nm": "thinking", "ddd": 0, "assets": [], "layers": layers}
    (HERE / "thinking.json").write_text(json.dumps(lottie) + "\n")


narration()
music()
effects()
background()
indicator()
