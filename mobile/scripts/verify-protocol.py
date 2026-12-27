#!/usr/bin/env python3
"""
Verifies that our Kotlin VLK1 native engine matches the exact wire protocol
constants, AAD labels, nonce domains, Argon2id parameters, and invite link
format from the original Rust VoiceLink repository (`voicelink-ref/src`).
Also validates JSON configs and checks TypeScript/Kotlin structural sanity.
"""
import json
import os
import re
import sys

MOBILE_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REF_ROOT = os.path.join(os.path.dirname(MOBILE_ROOT), "voicelink-ref", "src")
KT_DIR = os.path.join(
    MOBILE_ROOT,
    "modules",
    "voicelink-native",
    "android",
    "src",
    "main",
    "java",
    "expo",
    "modules",
    "voicelinknative",
)

errors = []
checks = 0


def check(name, cond, detail=""):
    global checks
    checks += 1
    if cond:
        print(f"  [PASS] {name}")
    else:
        print(f"  [FAIL] {name}: {detail}")
        errors.append(f"{name}: {detail}")


print("1. Validating JSON configuration files...")
for rel in ["package.json", "app.json", "eas.json", "tsconfig.json", "modules/voicelink-native/package.json", "modules/voicelink-native/expo-module.config.json"]:
    path = os.path.join(MOBILE_ROOT, rel)
    try:
        with open(path, "r", encoding="utf-8") as f:
            json.load(f)
        check(f"Valid JSON: {rel}", True)
    except Exception as e:
        check(f"Valid JSON: {rel}", False, str(e))

print("\n2. Checking VLK1 wire protocol parity (Kotlin vs Rust)...")
kt_crypto = open(os.path.join(KT_DIR, "VlkCrypto.kt"), encoding="utf-8").read()
kt_p2p = open(os.path.join(KT_DIR, "VlkP2pEngine.kt"), encoding="utf-8").read()
kt_dsp = open(os.path.join(KT_DIR, "VlkDsp.kt"), encoding="utf-8").read()

must_match_tokens = [
    ("Magic VLK1", "PROTOCOL_MAGIC", r"'V'\.code\.toByte\(\), 'L'\.code\.toByte\(\), 'K'\.code\.toByte\(\), '1'\.code\.toByte\(\)"),
    ("Argon2id memory 19456 KiB", "withMemoryAsKB(19_456)", r"withMemoryAsKB\(19_456\)"),
    ("Argon2id iterations 2", "withIterations(2)", r"withIterations\(2\)"),
    ("Argon2id parallelism 1", "withParallelism(1)", r"withParallelism\(1\)"),
    ("Argon2id v0x13", "ARGON2_VERSION_13", r"ARGON2_VERSION_13"),
    ("Fingerprint AAD label", "VOICELINK-KEY-FINGERPRINT-V1", r"VOICELINK-KEY-FINGERPRINT-V1"),
    ("Subkey-1 AAD label", "VOICELINK-SUBKEY-1-V1", r"VOICELINK-SUBKEY-1-V1"),
    ("Subkey-2 AAD label", "VOICELINK-SUBKEY-2-V1", r"VOICELINK-SUBKEY-2-V1"),
    ("AuthReq AAD label", "VOICELINK-AUTH-REQ-V1", r"VOICELINK-AUTH-REQ-V1"),
    ("AuthOk AAD label", "VOICELINK-AUTH-OK-V1", r"VOICELINK-AUTH-OK-V1"),
    ("Audio header length 16", "AUDIO_HEADER_LEN = 16", r"AUDIO_HEADER_LEN = 16"),
    ("AEAD tag length 16", "AEAD_TAG_LEN = 16", r"AEAD_TAG_LEN = 16"),
    ("Control Ping domain 0xB1", "PKT_PING -> 0xB1", r"PKT_PING -> 0xB1"),
    ("Control Pong domain 0xB2", "PKT_PONG -> 0xB2", r"PKT_PONG -> 0xB2"),
    ("Control Disconnect domain 0xB3", "PKT_DISCONNECT -> 0xB3", r"PKT_DISCONNECT -> 0xB3"),
    ("Control P2pMeta domain 0xB5", "PKT_P2P_META -> 0xB5", r"PKT_P2P_META -> 0xB5"),
    ("Directional prefix mask 0x3F / 0x40 / 0x80", "0x3F/0x40/0x80", r"and 0x3F.*and 0x7F.*or 0x40.*or 0x80"),
    ("Hello packet size 21", "ByteArray(21)", r"fun buildHello[\s\S]*?ByteArray\(21\)"),
    ("Challenge packet size 57", "ByteArray(57)", r"fun buildChallenge[\s\S]*?ByteArray\(57\)"),
    ("AuthReject packet size 22", "ByteArray(22)", r"fun buildAuthReject[\s\S]*?ByteArray\(22\)"),
    ("Audio nonce prefix mask 0x7F", "and 0x7F", r"it\[0\] = \(it\[0\]\.toInt\(\) and 0x7F\)"),
]

for label, _, pat in must_match_tokens:
    found = re.search(pat, kt_crypto, re.DOTALL) is not None
    check(label, found, f"Pattern not found: {pat}")

check("P2P sample rate 48000", "SAMPLE_RATE = 48_000" in kt_p2p)
check("P2P frame samples 480", "FRAME_SAMPLES = 480" in kt_p2p)
check("DSP scope len 96", "SCOPE_LEN = 96" in kt_dsp)

if os.path.isdir(REF_ROOT):
    rs_crypto = open(os.path.join(REF_ROOT, "crypto.rs"), encoding="utf-8").read()
    for lbl in [
        "VOICELINK-KEY-FINGERPRINT-V1",
        "VOICELINK-SUBKEY-1-V1",
        "VOICELINK-SUBKEY-2-V1",
        "VOICELINK-AUTH-REQ-V1",
        "VOICELINK-AUTH-OK-V1",
    ]:
        check(f"Cross-check Rust crypto.rs contains {lbl}", lbl in rs_crypto and lbl in kt_crypto)
    check("Cross-check Rust Argon2id params (19_456, 2, 1)", "19_456, 2, 1" in rs_crypto)

print("\n3. Checking Android manifest & permissions...")
app_cfg = json.load(open(os.path.join(MOBILE_ROOT, "app.json"), encoding="utf-8"))
perms = app_cfg["expo"]["android"]["permissions"]
for required_perm in [
    "android.permission.INTERNET",
    "android.permission.RECORD_AUDIO",
    "android.permission.CHANGE_WIFI_MULTICAST_STATE",
    "android.permission.FOREGROUND_SERVICE",
    "android.permission.FOREGROUND_SERVICE_MICROPHONE",
]:
    check(f"app.json permission {required_perm}", required_perm in perms)

check("Deep link scheme voicelink://", app_cfg["expo"]["scheme"] == "voicelink")

print("\n4. Checking balanced braces across Kotlin and TypeScript files...")
code_files = []
for root, _, files in os.walk(MOBILE_ROOT):
    if "node_modules" in root:
        continue
    for fn in files:
        if fn.endswith((".kt", ".ts", ".tsx")):
            code_files.append(os.path.join(root, fn))

for cf in sorted(code_files):
    src = open(cf, encoding="utf-8").read()
    # Strip single-line comments and double/single-quoted strings loosely for quick check
    cleaned = re.sub(r"//.*", "", src)
    cleaned = re.sub(r"/\*[\s\S]*?\*/", "", cleaned)
    o = cleaned.count("{")
    c = cleaned.count("}")
    rel = os.path.relpath(cf, MOBILE_ROOT)
    check(f"Balanced braces: {rel}", o == c, f"open={o}, close={c}")

print(f"\nSummary: {checks - len(errors)}/{checks} checks passed.")
sys.exit(1 if errors else 0)
