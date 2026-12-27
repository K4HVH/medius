"""ctypes layer over the medius_capi C ABI."""

from __future__ import annotations

import ctypes
import os
import sys
from ctypes.util import find_library
from pathlib import Path

# The header's MEDIUS_ABI_VERSION these mirrors follow; the tests hold it to the header, and import
# refuses a library whose medius_abi_version() reports another number.
ABI_VERSION = 13

MEDIUS_MAX_USAGES = 256
MEDIUS_CLIP_TRIG_MAX = 32
MEDIUS_CLIP_PKT_TRIG_MAX = 8
MEDIUS_MAX_LOCKS = 256
MEDIUS_MAX_LOG_TEXT = 512
MEDIUS_MAX_PATH = 512
MEDIUS_MAX_PRODUCT = 128
MEDIUS_MAX_SERIAL = 128
MEDIUS_MAX_NAME = 33
MEDIUS_MAX_CATCH_ENTRIES = 32
MEDIUS_MAX_TRAFFIC_BYTES = 180
MEDIUS_MAX_REWRITE_ENTRIES = 32
MEDIUS_MAX_PATCH_ENTRIES = 16
MEDIUS_MAX_TRANSFORM_ENTRIES = 32
MEDIUS_MAX_REWRITE_MATCH = 16
MEDIUS_MAX_PKT_MATCH = 16
MEDIUS_MAX_DEV_PAYLOAD = 512
MEDIUS_MAX_TRANSFER_OUT = 501
MEDIUS_MAX_TRANSFER_REPLY = 65536
MEDIUS_ALL_INPUT_FILTERS = 8
MEDIUS_PAD_EFFECT_BYTES = 11
MEDIUS_PAD_DURATION_NONE = 0xFFFF

# CATCH wildcard sentinels.
MEDIUS_CATCH_CLASS_ANY = 0xFF
MEDIUS_CATCH_ID_ANY = 0xFFFF
MEDIUS_CLOCK_AGE_NONE = 0xFFFFFFFF
# MediusClockEstimate.rate_ppb when the box has fitted no drift rate; a fitted 0 means the crystals
# match.
MEDIUS_CLOCK_RATE_NONE = -0x80000000

u8 = ctypes.c_uint8
u16 = ctypes.c_uint16
u32 = ctypes.c_uint32
f64 = ctypes.c_double
u64 = ctypes.c_uint64
i16 = ctypes.c_int16
i32 = ctypes.c_int32
usize = ctypes.c_size_t
c_bool = ctypes.c_bool
HANDLE = ctypes.c_void_p
PHANDLE = ctypes.POINTER(ctypes.c_void_p)


class MediusPortInfo(ctypes.Structure):
    _fields_ = [
        ("path", ctypes.c_char * MEDIUS_MAX_PATH),
        ("vid", u16),
        ("pid", u16),
        ("serial", ctypes.c_char * MEDIUS_MAX_SERIAL),
        ("has_serial", u8),
    ]


class MediusMotion(ctypes.Structure):
    _fields_ = [
        ("kind", u8),
        ("dx", i16),
        ("dy", i16),
        ("wheel", i16),
        ("pan", i16),
        ("id", u8),
        ("x", i32),
        ("y", i32),
        ("z", i32),
    ]


class MediusUsage(ctypes.Structure):
    _fields_ = [("kind", u8), ("id", u16)]


class MediusClipSource(ctypes.Structure):
    _fields_ = [("kind", u8), ("usage", MediusUsage), ("id", u16)]


class MediusClipTrigger(ctypes.Structure):
    _fields_ = [
        ("on", MediusClipSource),
        ("level", i32),
        ("edge", u8),
        ("action", u8),
        ("consume", u8),
        ("once_per_run", u8),
    ]


class MediusClipTriggers(ctypes.Structure):
    _fields_ = [("n", u16), ("entries", MediusClipTrigger * MEDIUS_CLIP_TRIG_MAX)]


class MediusClipPacketTrigger(ctypes.Structure):
    _fields_ = [
        ("class_", u8),
        ("id", u16),
        ("direction", u8),
        ("action", u8),
        ("consume", u8),
        ("once_per_run", u8),
        ("selector_len", u8),
        ("match_len", u16),
        ("mask_len", u16),
        ("match_bytes", u8 * MEDIUS_MAX_PKT_MATCH),
        ("mask", u8 * MEDIUS_MAX_PKT_MATCH),
        ("hits", u16),
    ]


class MediusClipSettings(ctypes.Structure):
    _fields_ = [
        ("autolock_bits", u16),
        ("loop_", u8),
        ("retain", u8),
        ("finalized", u8),
        ("ride", u8),
        ("packet_triggers", MediusClipPacketTrigger * MEDIUS_CLIP_PKT_TRIG_MAX),
        ("packet_n", u8),
    ]


class MediusLockTarget(ctypes.Structure):
    _fields_ = [("kind", u8), ("usage", MediusUsage), ("id", u16)]


class MediusOutputTarget(ctypes.Structure):
    _fields_ = [("kind", u8), ("id", u16)]


class MediusTriggerEffect(ctypes.Structure):
    _fields_ = [("kind", u8), ("start", u8), ("end", u8), ("strength", u8), ("hz", u8)]


class MediusOutputValue(ctypes.Structure):
    _fields_ = [
        ("kind", u8),
        ("level", i32),
        ("on", u8),
        ("r", u8),
        ("g", u8),
        ("b", u8),
        ("effect", MediusTriggerEffect),
    ]


class MediusVersion(ctypes.Structure):
    _fields_ = [
        ("proto_ver", u8),
        ("fw_major", u8),
        ("fw_minor", u8),
        ("fw_patch", u8),
        ("mac", u8 * 6),
        ("name", ctypes.c_char * MEDIUS_MAX_NAME),
    ]


class MediusChipFirmware(ctypes.Structure):
    _fields_ = [
        ("major", u8),
        ("minor", u8),
        ("patch", u8),
        ("slot", u8),
        ("state", u8),
    ]


class MediusFirmwareInfo(ctypes.Structure):
    _fields_ = [
        ("device", MediusChipFirmware),
        ("host_present", u8),
        ("host", MediusChipFirmware),
        ("slot_size", u32),
        ("device_staged", u8),
        ("host_staged", u8),
    ]


class MediusUpdateError(ctypes.Structure):
    _fields_ = [("op", u8), ("status", u8), ("arg", u32)]


class MediusHealth(ctypes.Structure):
    _fields_ = [
        ("link_up", u8),
        ("mouse_attached", u8),
        ("clone_configured", u8),
        ("injection_active", u8),
        ("rate_confident", u8),
        ("lock_on", u8),
        ("catch_on", u8),
        ("kbd_attached", u8),
        ("rewrite_on", u8),
        ("patch_on", u8),
        ("transform_on", u8),
        ("pad_attached", u8),
    ]


class MediusDeviceInfo(ctypes.Structure):
    _fields_ = [
        ("vid", u16),
        ("pid", u16),
        ("bcd_device", u16),
        ("bcd_usb", u16),
        ("has_serial", u8),
        ("has_bos", u8),
        ("kind", u8),
        ("product", ctypes.c_char * MEDIUS_MAX_PRODUCT),
    ]


class MediusBoxInfo(ctypes.Structure):
    _fields_ = [
        ("port", MediusPortInfo),
        ("version", MediusVersion),
        ("device", MediusDeviceInfo),
        ("has_device", u8),
    ]


class MediusMouseCaps(ctypes.Structure):
    _fields_ = [
        ("n_buttons", u8),
        ("has_x", u8),
        ("has_y", u8),
        ("has_wheel", u8),
        ("pan", u8),
        ("has_report_id", u8),
        ("n_hid", u8),
    ]


class MediusKbdCaps(ctypes.Structure):
    _fields_ = [
        ("n_keys", u8),
        ("nkro", u8),
        ("has_consumer", u8),
        ("has_system", u8),
        ("has_report_id", u8),
        ("lights", u64),
    ]


class MediusPadCaps(ctypes.Structure):
    _fields_ = [
        ("kind", u8),
        ("buttons", u64),
        ("axes", u8),
        ("motion", u8),
        ("touch", u8),
        ("outputs", u16),
    ]


class MediusCaps(ctypes.Structure):
    _fields_ = [
        ("mouse", MediusMouseCaps),
        ("keyboard", MediusKbdCaps),
        ("mouse_change_driven", u8),
        ("kbd_change_driven", u8),
        ("pad", MediusPadCaps),
    ]


class MediusRate(ctypes.Structure):
    _fields_ = [
        ("native_period_us", u16),
        ("poll_period_us", u16),
        ("confident", u8),
        ("change_driven", u8),
    ]


class MediusStats(ctypes.Structure):
    _fields_ = [
        ("inject_emits", u32),
        ("tx_drops", u16),
        ("tx_merges", u16),
        ("tx_maxdepth", u8),
        ("tx_wedges", u8),
        ("wakeups", u16),
        ("reset_count", u16),
        ("config_count", u16),
        ("link_rx_drops", u32),
        ("host_rx_drops", u32),
        ("relay_drops", u32),
        ("session", u16),
        ("host_restarts", u16),
        ("audio_in_drops", u32),
        ("audio_out_drops", u32),
    ]


class MediusLockEntry(ctypes.Structure):
    _fields_ = [
        ("target", MediusLockTarget),
        ("is_blanket", c_bool),
        ("direction", u8),
        ("scale", i16),
    ]


class MediusLocks(ctypes.Structure):
    _fields_ = [("n", u16), ("entries", MediusLockEntry * MEDIUS_MAX_LOCKS)]


class MediusCatchFilter(ctypes.Structure):
    _fields_ = [("class_", u8), ("id", u16), ("direction", u8), ("capture", u8)]


class MediusCatchEntry(ctypes.Structure):
    _fields_ = [("filter", MediusCatchFilter), ("dropped", u16)]


class MediusClockEstimate(ctypes.Structure):
    _fields_ = [("offset_us", i32), ("rate_ppb", i32), ("delay_us", u16), ("age_ms", u32)]


class MediusCatchState(ctypes.Structure):
    _fields_ = [
        ("table_full", u8),
        ("dropped", u32),
        ("clock", MediusClockEstimate),
        ("n", u16),
        ("entries", MediusCatchEntry * MEDIUS_MAX_CATCH_ENTRIES),
    ]


class MediusImperfectStatus(ctypes.Structure):
    _fields_ = [("allowed", u8), ("over_capacity", u8), ("clone_imperfect", u8)]


# Advanced control layer (§3.14): control transfers, rewrite rules, descriptor patches.
# test_ctypes_structs_match_the_c_header checks each mirror field-for-field against medius.h.
class MediusSetup(ctypes.Structure):
    _fields_ = [
        ("request_type", u8),
        ("request", u8),
        ("value", u16),
        ("index", u16),
        ("length", u16),
    ]


class MediusTransferOutcome(ctypes.Structure):
    _fields_ = [
        ("status", u8),
        ("stage", u8),
        ("len", usize),
    ]


class MediusRewriteRule(ctypes.Structure):
    _fields_ = [
        ("class_", u8),
        ("id", u16),
        ("direction", u8),
        ("action", u8),
        ("offset", u16),
        ("match_len", u16),
        ("mask_len", u16),
        ("payload_len", u16),
        ("match_bytes", u8 * MEDIUS_MAX_REWRITE_MATCH),
        ("mask", u8 * MEDIUS_MAX_REWRITE_MATCH),
        ("payload", u8 * MEDIUS_MAX_DEV_PAYLOAD),
    ]


class MediusRewriteEntry(ctypes.Structure):
    _fields_ = [
        ("class_", u8),
        ("id", u16),
        ("direction", u8),
        ("action", u8),
        ("match_len", u8),
        ("offset", u16),
        ("payload_len", u16),
        ("hits", u16),
    ]


class MediusRewriteTable(ctypes.Structure):
    _fields_ = [
        ("table_full", u8),
        ("generation", u8),
        ("n", u16),
        ("entries", MediusRewriteEntry * MEDIUS_MAX_REWRITE_ENTRIES),
    ]


class MediusPatch(ctypes.Structure):
    _fields_ = [
        ("section", u8),
        ("cfg", u8),
        ("index", u8),
        ("offset", u16),
        ("len", u16),
        ("bytes", u8 * MEDIUS_MAX_DEV_PAYLOAD),
    ]


class MediusPatchEntry(ctypes.Structure):
    _fields_ = [
        ("section", u8),
        ("cfg", u8),
        ("index", u8),
        ("offset", u16),
        ("len", u16),
    ]


class MediusPatchSet(ctypes.Structure):
    _fields_ = [
        ("applied", u8),
        ("pending", u8),
        ("refused", u8),
        ("table_full", u8),
        ("n", u16),
        ("entries", MediusPatchEntry * MEDIUS_MAX_PATCH_ENTRIES),
    ]


class MediusTransform(ctypes.Structure):
    _fields_ = [
        ("op", u8),
        ("source", MediusLockTarget),
        ("dest", MediusLockTarget),
        ("level", i32),
        ("amount", i32),
    ]


class MediusTransforms(ctypes.Structure):
    _fields_ = [
        ("table_full", u8),
        ("n", u16),
        ("entries", MediusTransform * MEDIUS_MAX_TRANSFORM_ENTRIES),
    ]


class MediusBearing(ctypes.Structure):
    _fields_ = [("window_ms", u16), ("mode", u8)]


class MediusEmitPaceStatus(ctypes.Structure):
    _fields_ = [
        ("mode", u8),
        ("fixed_hz", u16),
        ("resolved_hz", u16),
        ("force_hz", u16),
        ("advertised_hz", u16),
        ("force_active", u8),
    ]


class MediusRenderStatus(ctypes.Structure):
    _fields_ = [
        ("mode", u8),
        ("full", u8),
        ("ready", u8),
    ]


class MediusSpreadStatus(ctypes.Structure):
    _fields_ = [
        ("percent", u16),
        ("span_us", u32),
    ]


class MediusClipStatus(ctypes.Structure):
    _fields_ = [
        ("state", u8),
        ("free", u32),
        ("total", u32),
        ("played", u32),
        ("ticks", u32),
        ("underruns", u16),
        ("overruns", u16),
        ("seq_gaps", u16),
        ("xfers", u16),
        ("xfer_errs", u16),
        ("gated", u16),
        ("held_n", u16),
        ("held", MediusUsage * MEDIUS_MAX_USAGES),
    ]




class MediusCountersSnapshot(ctypes.Structure):
    _fields_ = [
        ("frames_tx", u64),
        ("frames_rx", u64),
        ("crc_drops", u64),
        ("reconnects", u64),
        ("restarts", u64),
    ]


class MediusMotionEvent(ctypes.Structure):
    _fields_ = [("dx", i16), ("dy", i16), ("dz", i16), ("pan", i16)]


class MediusUsageEvent(ctypes.Structure):
    # Mirrors MediusUsageEvent in medius.h.
    _fields_ = [
        ("class_", u8),
        ("direction", u8),
        ("n", u16),
        ("usages", MediusUsage * MEDIUS_MAX_USAGES),
    ]


class MediusTrafficEvent(ctypes.Structure):
    _fields_ = [
        ("class_", u8),
        ("id", u16),
        ("direction", u8),
        ("flags", u8),
        ("true_len", u16),
        ("len", u16),
        ("bytes", u8 * MEDIUS_MAX_TRAFFIC_BYTES),
    ]


class MediusBusEvent(ctypes.Structure):
    _fields_ = [("kind", u8), ("configuration", u8), ("interface", u8), ("alt", u8)]


class MediusPadAxisEvent(ctypes.Structure):
    _fields_ = [
        ("left_x", i16),
        ("left_y", i16),
        ("right_x", i16),
        ("right_y", i16),
        ("left_trigger", u16),
        ("right_trigger", u16),
    ]


class MediusPadMotionEvent(ctypes.Structure):
    _fields_ = [
        ("gyro_x", i32),
        ("gyro_y", i32),
        ("gyro_z", i32),
        ("accel_x", i32),
        ("accel_y", i32),
        ("accel_z", i32),
    ]


class MediusPadTouchEvent(ctypes.Structure):
    _fields_ = [("finger", u8), ("down", u8), ("x", u16), ("y", u16)]


class MediusPadEffect(ctypes.Structure):
    _fields_ = [
        ("kind", u8),
        ("start", u8),
        ("end", u8),
        ("strength", u8),
        ("hz", u8),
        ("raw", u8 * MEDIUS_PAD_EFFECT_BYTES),
    ]


class MediusPadOutputEvent(ctypes.Structure):
    _fields_ = [
        ("output", u8),
        ("level", u16),
        ("duration_ms", u16),
        ("r", u8),
        ("g", u8),
        ("b", u8),
        ("effect", MediusPadEffect),
    ]


class MediusCatchEventData(ctypes.Union):
    _fields_ = [
        ("motion", MediusMotionEvent),
        ("usages", MediusUsageEvent),
        ("traffic", MediusTrafficEvent),
        ("pad_axes", MediusPadAxisEvent),
        ("pad_motion", MediusPadMotionEvent),
        ("pad_touch", MediusPadTouchEvent),
        ("pad_output", MediusPadOutputEvent),
    ]


class MediusCatchEvent(ctypes.Structure):
    _fields_ = [("kind", u8), ("ts_us", u32), ("clock", u8), ("data", MediusCatchEventData)]


class MediusInputEvent(ctypes.Structure):
    _fields_ = [
        ("kind", u8),
        ("ts_us", u32),
        ("clock", u8),
        ("usage", MediusUsage),
        ("dx", i16),
        ("dy", i16),
        ("dz", i16),
        ("pan", i16),
        ("pad_axes", MediusPadAxisEvent),
        ("pad_motion", MediusPadMotionEvent),
        ("pad_touch", MediusPadTouchEvent),
    ]


class MediusStamped(ctypes.Structure):
    _fields_ = [("host_ns", u64), ("box_us", u64), ("excess_ns", u64)]


class MediusLogLine(ctypes.Structure):
    _fields_ = [("level", u8), ("text", ctypes.c_char * MEDIUS_MAX_LOG_TEXT)]


def _candidate_names():
    if sys.platform == "darwin":
        return ["libmedius_capi.dylib"]
    if os.name == "nt":
        return ["medius_capi.dll", "libmedius_capi.dll"]
    return ["libmedius_capi.so"]


def _load_library():
    # MEDIUS_LIB first, so dev/test runs can point at target/debug; then the
    # bundled binary beside this file; then the system loader.
    override = os.environ.get("MEDIUS_LIB")
    if override:
        return ctypes.CDLL(override)

    here = Path(__file__).resolve().parent
    for name in _candidate_names():
        bundled = here / name
        if bundled.exists():
            return ctypes.CDLL(str(bundled))

    for name in _candidate_names():
        try:
            return ctypes.CDLL(name)
        except OSError:
            continue
    found = find_library("medius_capi")
    if found:
        return ctypes.CDLL(found)
    raise OSError(
        "could not locate the medius_capi shared library; build it "
        "(cargo build -p medius-capi) and set MEDIUS_LIB to its path"
    )


def _check_abi(library):
    # The structs above hand-copy medius.h. A library built from another header lays them out
    # differently, so a call through a changed struct misreads it or overruns its buffer.
    fn = library.medius_abi_version
    fn.restype = u32
    fn.argtypes = []
    got = int(fn())
    if got != ABI_VERSION:
        raise ImportError(
            f"{library._name} is medius C ABI {got}, this package is built for ABI {ABI_VERSION}; "
            "install the matching medius package, or point MEDIUS_LIB at a library from the same "
            "release"
        )


lib = _load_library()
_check_abi(lib)


def _decl(name, restype, argtypes, optional=False):
    try:
        fn = getattr(lib, name)
    except AttributeError:
        if optional:
            return None
        raise
    fn.restype = restype
    fn.argtypes = argtypes
    return fn


_decl("medius_device_open", i32, [ctypes.c_char_p, PHANDLE])
_decl("medius_device_find", i32, [PHANDLE])
_decl("medius_device_open_by_id", i32, [ctypes.c_char_p, PHANDLE])
_decl("medius_device_open_for_update", i32, [ctypes.c_char_p, PHANDLE])
_decl("medius_device_is_update_only", ctypes.c_bool, [HANDLE])
_decl("medius_device_find_mouse_box", i32, [PHANDLE])
_decl("medius_device_find_keyboard_box", i32, [PHANDLE])
_decl("medius_device_find_pad_box", i32, [PHANDLE])
_decl("medius_device_clone", HANDLE, [HANDLE])
_decl("medius_device_free", None, [HANDLE])
_decl("medius_find_ports", usize, [ctypes.POINTER(MediusPortInfo), usize, ctypes.POINTER(usize)])
_decl("medius_list", usize, [ctypes.POINTER(MediusBoxInfo), usize, ctypes.POINTER(usize)])

_decl("medius_device_move_rel", i32, [HANDLE, i16, i16])
_decl("medius_device_wheel", i32, [HANDLE, i16])
_decl("medius_device_move_rel_now", i32, [HANDLE, i16, i16])
_decl("medius_device_wheel_now", i32, [HANDLE, i16])
_decl("medius_device_pan", i32, [HANDLE, i16])
_decl("medius_device_pan_now", i32, [HANDLE, i16])
_decl("medius_device_flush_motion", i32, [HANDLE])
_decl("medius_device_discard_motion", i32, [HANDLE])
_decl("medius_device_move_axis", i32, [HANDLE, MediusMotion, u8, u8])
for _now in ("", "_now"):
    _decl(f"medius_device_move_stick{_now}", i32, [HANDLE, u8, i32, i32])
    _decl(f"medius_device_move_trigger{_now}", i32, [HANDLE, u8, i32])
    _decl(f"medius_device_move_gyro{_now}", i32, [HANDLE, i32, i32, i32])
    _decl(f"medius_device_move_accel{_now}", i32, [HANDLE, i32, i32, i32])
    _decl(f"medius_device_move_finger{_now}", i32, [HANDLE, u8, u16, u16])
_decl("medius_device_inject", i32, [HANDLE, MediusUsage, u8])
_decl("medius_device_press", i32, [HANDLE, MediusUsage])
_decl("medius_device_soft_release", i32, [HANDLE, MediusUsage])
_decl("medius_device_force_release", i32, [HANDLE, MediusUsage])
_decl("medius_device_output", i32, [HANDLE, MediusOutputTarget, MediusOutputValue])
_decl("medius_device_release_output", i32, [HANDLE, MediusOutputTarget])
_decl("medius_device_lock", i32, [HANDLE, MediusLockTarget, u8])
_decl("medius_device_unlock", i32, [HANDLE, MediusLockTarget, u8])
_decl("medius_device_lock_all", i32, [HANDLE, u8, u8])
_decl("medius_device_unlock_all", i32, [HANDLE, u8, u8])
_decl("medius_device_scale", i32, [HANDLE, MediusLockTarget, u8, i16])
_decl("medius_device_scale_all", i32, [HANDLE, u8, u8, i16])
_decl("medius_device_led", i32, [HANDLE, u8, u8, u8])
_decl("medius_device_reset", i32, [HANDLE])
_decl("medius_device_factory_reset", i32, [HANDLE])
_decl("medius_device_reapply", i32, [HANDLE])
_decl("medius_device_reconnect", i32, [HANDLE])
_decl("medius_device_reboot", i32, [HANDLE, u8])
_decl("medius_device_allow_imperfect_clones", i32, [HANDLE, c_bool])
_decl("medius_device_set_movement_riding", i32, [HANDLE, c_bool, u32])
_decl("medius_device_set_bearing", i32, [HANDLE, u16, u8])
_decl("medius_device_set_emit_pace", i32, [HANDLE, u8, u16, u16])
_decl("medius_device_set_render", i32, [HANDLE, u8, c_bool])
_decl("medius_device_set_spread", i32, [HANDLE, u16])
_decl("medius_device_set_exact_polling", i32, [HANDLE, c_bool])
_decl("medius_device_set_name", i32, [HANDLE, ctypes.c_char_p])
_decl("medius_device_clear_name", i32, [HANDLE])

_decl("medius_device_query_version", i32, [HANDLE, ctypes.POINTER(MediusVersion)])
_decl("medius_device_query_health", i32, [HANDLE, ctypes.POINTER(MediusHealth)])
_decl("medius_device_device_info", i32, [HANDLE, ctypes.POINTER(MediusDeviceInfo)])
_decl("medius_device_caps", i32, [HANDLE, ctypes.POINTER(MediusCaps)])
_decl("medius_device_query_rate", i32, [HANDLE, ctypes.POINTER(MediusRate)])
_decl("medius_device_query_stats", i32, [HANDLE, ctypes.POINTER(MediusStats)])
_decl("medius_device_query_locks", i32, [HANDLE, ctypes.POINTER(MediusLocks)])
_decl("medius_device_query_bearing", i32, [HANDLE, ctypes.POINTER(MediusBearing)])
_decl("medius_device_query_clip_triggers", i32, [HANDLE, ctypes.POINTER(MediusClipTriggers)])
_decl("medius_device_query_catch", i32, [HANDLE, ctypes.POINTER(MediusCatchState)])
_decl("medius_device_query_imperfect", i32, [HANDLE, ctypes.POINTER(MediusImperfectStatus)])
_decl(
    "medius_device_query_movement_riding",
    i32,
    [HANDLE, ctypes.POINTER(c_bool), ctypes.POINTER(u32)],
)
_decl("medius_device_query_emit_pace", i32, [HANDLE, ctypes.POINTER(MediusEmitPaceStatus)])
_decl("medius_device_query_render", i32, [HANDLE, ctypes.POINTER(MediusRenderStatus)])
_decl("medius_device_query_spread", i32, [HANDLE, ctypes.POINTER(MediusSpreadStatus)])
_decl("medius_device_query_exact_polling", i32, [HANDLE, ctypes.POINTER(c_bool)])
_decl("medius_device_counters", i32, [HANDLE, ctypes.POINTER(MediusCountersSnapshot)])

_decl("medius_device_raw", i32, [HANDLE, u8, u8, ctypes.POINTER(u8), usize])
_decl(
    "medius_device_transfer",
    i32,
    [
        HANDLE,
        u8,
        MediusSetup,
        ctypes.POINTER(u8),
        usize,
        ctypes.POINTER(u8),
        usize,
        ctypes.POINTER(MediusTransferOutcome),
    ],
)
_decl(
    "medius_device_transfer_timeout",
    i32,
    [
        HANDLE,
        u8,
        MediusSetup,
        ctypes.POINTER(u8),
        usize,
        u32,
        ctypes.POINTER(u8),
        usize,
        ctypes.POINTER(MediusTransferOutcome),
    ],
)
_decl("medius_device_set_rewrite", i32, [HANDLE, ctypes.POINTER(MediusRewriteRule)])
_decl("medius_device_remove_rewrite", i32, [HANDLE, ctypes.POINTER(MediusRewriteRule)])
_decl("medius_device_clear_rewrite", i32, [HANDLE])
_decl("medius_device_query_rewrite", i32, [HANDLE, ctypes.POINTER(MediusRewriteTable)])
_decl("medius_device_query_rewrite_entry", i32, [HANDLE, u8, ctypes.POINTER(MediusRewriteRule)])
_decl("medius_device_set_patch", i32, [HANDLE, ctypes.POINTER(MediusPatch)])
_decl("medius_device_apply_patch", i32, [HANDLE])
_decl("medius_device_clear_patch", i32, [HANDLE])
_decl("medius_device_query_patches", i32, [HANDLE, ctypes.POINTER(MediusPatchSet)])
_decl("medius_device_query_patch_entry", i32, [HANDLE, u8, ctypes.POINTER(MediusPatch)])
_decl("medius_device_transform", i32, [HANDLE, ctypes.POINTER(MediusTransform)])
_decl("medius_device_untransform", i32, [HANDLE, ctypes.POINTER(MediusTransform)])
_decl("medius_device_clear_transforms", i32, [HANDLE])
_decl("medius_device_transform_swap", i32, [HANDLE, MediusLockTarget, MediusLockTarget])
_decl("medius_device_transform_remap", i32, [HANDLE, MediusLockTarget, MediusLockTarget])
_decl("medius_device_transform_copy", i32, [HANDLE, MediusLockTarget, MediusLockTarget])
_decl("medius_device_query_transforms", i32, [HANDLE, ctypes.POINTER(MediusTransforms)])

_decl("medius_default_query_timeout_ms", u32, [])
_decl("medius_default_transfer_timeout_ms", u32, [])
_decl("medius_default_keepalive_cadence_ms", u32, [])
_decl("medius_abi_version", u32, [])
_decl("medius_version_string", ctypes.c_char_p, [])
_decl("medius_last_error_message", usize, [ctypes.c_char_p, usize])
_decl("medius_last_error_proto_ver", u8, [])
_decl("medius_last_error_update", c_bool, [ctypes.POINTER(MediusUpdateError)])

_decl("medius_usage_button", MediusUsage, [u8])
_decl("medius_usage_key", MediusUsage, [u8])
_decl("medius_usage_media", MediusUsage, [u16])
_decl("medius_usage_pad_button", MediusUsage, [u8])
_decl("medius_usage_pad_touch", MediusUsage, [u8])
_decl("medius_usage_key_light", MediusUsage, [u8])
_decl("medius_motion_cursor", MediusMotion, [i16, i16])
_decl("medius_motion_wheel", MediusMotion, [i16])
_decl("medius_motion_pan", MediusMotion, [i16])
_decl("medius_motion_stick", MediusMotion, [u8, i32, i32])
_decl("medius_motion_trigger", MediusMotion, [u8, i32])
_decl("medius_motion_gyro", MediusMotion, [i32, i32, i32])
_decl("medius_motion_accel", MediusMotion, [i32, i32, i32])
_decl("medius_motion_finger", MediusMotion, [u8, u16, u16])
_decl("medius_lock_target_axis", MediusLockTarget, [u8])
_decl("medius_lock_target_usage", MediusLockTarget, [MediusUsage])
_decl("medius_lock_target_pad_axis", MediusLockTarget, [u8])
_decl("medius_lock_target_pad_motion", MediusLockTarget, [u8])
_decl("medius_lock_target_pad_motor", MediusLockTarget, [u8])
_decl("medius_lock_target_pad_haptic", MediusLockTarget, [u8])
_decl("medius_lock_target_pad_touch_axis", MediusLockTarget, [u8])
_decl("medius_lock_target_pad_light", MediusLockTarget, [u8])
_decl("medius_lock_target_pad_effect", MediusLockTarget, [u8])
_decl("medius_output_target_pad_motor", MediusOutputTarget, [u8])
_decl("medius_output_target_pad_trigger", MediusOutputTarget, [u8])
_decl("medius_output_target_pad_light", MediusOutputTarget, [u8])
_decl("medius_output_target_key_light", MediusOutputTarget, [u8])
_decl("medius_output_value_level", MediusOutputValue, [i32])
_decl("medius_output_value_on", MediusOutputValue, [c_bool])
_decl("medius_output_value_colour", MediusOutputValue, [u8, u8, u8])
_decl("medius_output_value_effect", MediusOutputValue, [MediusTriggerEffect])
_decl("medius_trigger_effect_off", MediusTriggerEffect, [])
_decl("medius_trigger_effect_feedback", MediusTriggerEffect, [u8, u8, u8])
_decl("medius_trigger_effect_weapon", MediusTriggerEffect, [u8, u8, u8])
_decl("medius_trigger_effect_vibration", MediusTriggerEffect, [u8, u8, u8, u8])
_decl("medius_transform_remap", MediusTransform, [MediusLockTarget, MediusLockTarget])
_decl("medius_transform_copy", MediusTransform, [MediusLockTarget, MediusLockTarget])
_decl("medius_transform_swap", MediusTransform, [MediusLockTarget, MediusLockTarget])
_decl("medius_transform_past", MediusTransform, [MediusTransform, i32])
_decl("medius_transform_amount", MediusTransform, [MediusTransform, i32])
_decl("medius_transform_scaled", MediusTransform, [MediusTransform, f64])
_decl("medius_clip_source_usage", MediusClipSource, [MediusUsage])
_decl("medius_clip_source_axis", MediusClipSource, [u8])
_decl("medius_clip_source_pad_axis", MediusClipSource, [u8])
_decl("medius_clip_source_pad_motion", MediusClipSource, [u8])
_decl("medius_clip_source_pad_touch_axis", MediusClipSource, [u8])
_decl("medius_clip_source_pad_output", MediusClipSource, [u8])
_decl("medius_clip_source_bus", MediusClipSource, [u8])
_decl("medius_locks_is_locked", c_bool, [ctypes.POINTER(MediusLocks), MediusLockTarget, u8])
_decl("medius_locks_scale_of", i16, [ctypes.POINTER(MediusLocks), MediusLockTarget, u8])
_decl("medius_rate_native_hz", c_bool, [MediusRate, ctypes.POINTER(ctypes.c_float)])
_decl("medius_usage_event_is_held", c_bool, [ctypes.POINTER(MediusUsageEvent), MediusUsage])
_decl("medius_catch_filter_watch", MediusCatchFilter, [MediusUsage])
_decl("medius_catch_filter_watch_axis", MediusCatchFilter, [u8])
_decl("medius_catch_filter_watch_class", MediusCatchFilter, [u8])
_decl("medius_catch_filter_watch_axes", MediusCatchFilter, [])
_decl("medius_catch_filter_watch_pad_axis", MediusCatchFilter, [u8])
_decl("medius_catch_filter_watch_pad_axes", MediusCatchFilter, [])
_decl("medius_catch_filter_watch_pad_motion", MediusCatchFilter, [u8])
_decl("medius_catch_filter_watch_pad_motions", MediusCatchFilter, [])
_decl("medius_catch_filter_watch_pad_output", MediusCatchFilter, [u8])
_decl("medius_catch_filter_watch_pad_outputs", MediusCatchFilter, [])
_decl("medius_catch_filter_all_input", usize, [ctypes.POINTER(MediusCatchFilter), usize])
_decl("medius_catch_filter_traffic", MediusCatchFilter, [u8, u16])
_decl("medius_catch_filter_traffic_class", MediusCatchFilter, [u8])
_decl("medius_catch_filter_everything", MediusCatchFilter, [])
_decl("medius_catch_filter_with_direction", MediusCatchFilter, [MediusCatchFilter, u8])
_decl("medius_catch_filter_with_capture", MediusCatchFilter, [MediusCatchFilter, u8])
_decl("medius_catch_filter_on_press", MediusCatchFilter, [MediusCatchFilter])
_decl("medius_catch_filter_on_release", MediusCatchFilter, [MediusCatchFilter])
_decl("medius_catch_filter_inbound", MediusCatchFilter, [MediusCatchFilter])
_decl("medius_catch_filter_outbound", MediusCatchFilter, [MediusCatchFilter])
_decl("medius_catch_filter_same_address", c_bool, [MediusCatchFilter, MediusCatchFilter])
_decl("medius_catch_class_is_input", c_bool, [u8])
_decl("medius_catch_class_is_traffic", c_bool, [u8])
_decl("medius_traffic_event_truncated", c_bool, [ctypes.POINTER(MediusTrafficEvent)])
_decl("medius_traffic_event_setup", ctypes.POINTER(u8), [ctypes.POINTER(MediusTrafficEvent)])
_decl(
    "medius_traffic_event_data",
    ctypes.POINTER(u8),
    [ctypes.POINTER(MediusTrafficEvent), ctypes.POINTER(usize)],
)
_decl(
    "medius_traffic_event_control_status",
    c_bool,
    [ctypes.POINTER(MediusTrafficEvent), ctypes.POINTER(u8)],
)
_decl(
    "medius_traffic_event_bus_event",
    c_bool,
    [ctypes.POINTER(MediusTrafficEvent), ctypes.POINTER(MediusBusEvent)],
)
_decl(
    "medius_traffic_event_transfer_status",
    c_bool,
    [ctypes.POINTER(MediusTrafficEvent), ctypes.POINTER(u8)],
)
_decl("medius_traffic_event_rule_acted", c_bool, [ctypes.POINTER(MediusTrafficEvent)])
_decl("medius_traffic_event_bulk_end_of_transfer", c_bool, [ctypes.POINTER(MediusTrafficEvent)])
_decl("medius_traffic_event_zlp", c_bool, [ctypes.POINTER(MediusTrafficEvent)])
_decl("medius_clip_status_is_held", c_bool, [ctypes.POINTER(MediusClipStatus), MediusUsage])
_decl("medius_caps_has_mouse", c_bool, [MediusCaps])
_decl("medius_caps_has_keyboard", c_bool, [MediusCaps])
_decl("medius_caps_has_pad", c_bool, [MediusCaps])
_decl("medius_caps_is_composite", c_bool, [MediusCaps])
_decl("medius_device_info_is_cloned", c_bool, [MediusDeviceInfo])

_decl(
    "medius_device_catch_events",
    i32,
    [HANDLE, ctypes.POINTER(MediusCatchFilter), usize, PHANDLE],
)
_decl("medius_event_stream_clone", HANDLE, [HANDLE])
_decl("medius_event_stream_free", None, [HANDLE])
_decl("medius_event_stream_close", None, [HANDLE])
_decl("medius_event_stream_recv", i32, [HANDLE, ctypes.POINTER(MediusCatchEvent)])
_decl("medius_event_stream_try_recv", c_bool, [HANDLE, ctypes.POINTER(MediusCatchEvent)])
_decl("medius_event_stream_recv_timeout", c_bool, [HANDLE, u64, ctypes.POINTER(MediusCatchEvent)])
_decl("medius_event_stream_dropped", u64, [HANDLE])
_decl("medius_event_stream_is_connected", c_bool, [HANDLE])
_decl(
    "medius_device_input_events",
    i32,
    [HANDLE, ctypes.POINTER(MediusCatchFilter), usize, PHANDLE],
)
_decl("medius_input_stream_free", None, [HANDLE])
_decl("medius_input_stream_close", None, [HANDLE])
_decl("medius_input_stream_recv", i32, [HANDLE, ctypes.POINTER(MediusInputEvent)])
_decl("medius_input_stream_try_recv", c_bool, [HANDLE, ctypes.POINTER(MediusInputEvent)])
_decl("medius_input_stream_recv_timeout", c_bool, [HANDLE, u64, ctypes.POINTER(MediusInputEvent)])
_decl("medius_input_stream_dropped", u64, [HANDLE])
_decl("medius_input_stream_is_connected", c_bool, [HANDLE])
_decl(
    "medius_input_stream_held",
    usize,
    [HANDLE, u8, ctypes.POINTER(MediusUsage), usize],
)
_decl("medius_timeline_new", HANDLE, [])
_decl("medius_timeline_free", None, [HANDLE])
_decl(
    "medius_timeline_observe",
    c_bool,
    [HANDLE, ctypes.POINTER(MediusCatchEvent), u64, ctypes.POINTER(MediusStamped)],
)
_decl(
    "medius_timeline_observe_input",
    c_bool,
    [HANDLE, ctypes.POINTER(MediusInputEvent), u64, ctypes.POINTER(MediusStamped)],
)
_decl("medius_timeline_reset", None, [HANDLE, u8])
_decl("medius_timeline_samples", u64, [HANDLE, u8])
_decl("medius_device_logs", i32, [HANDLE, PHANDLE])
_decl("medius_log_stream_clone", HANDLE, [HANDLE])
_decl("medius_log_stream_free", None, [HANDLE])
_decl("medius_log_stream_close", None, [HANDLE])
_decl("medius_log_stream_recv", i32, [HANDLE, ctypes.POINTER(MediusLogLine)])
_decl("medius_log_stream_try_recv", c_bool, [HANDLE, ctypes.POINTER(MediusLogLine)])
_decl("medius_log_stream_recv_timeout", c_bool, [HANDLE, u64, ctypes.POINTER(MediusLogLine)])
_decl("medius_log_stream_is_connected", c_bool, [HANDLE])

_decl("medius_clip_frame_new", HANDLE, [])
_decl("medius_clip_frame_free", None, [HANDLE])
_decl("medius_clip_frame_clear", i32, [HANDLE])
_decl("medius_clip_frame_move", i32, [HANDLE, i16, i16])
_decl("medius_clip_frame_wheel", i32, [HANDLE, i16])
_decl("medius_clip_frame_pan", i32, [HANDLE, i16])
_decl("medius_clip_frame_edge", i32, [HANDLE, MediusUsage, u8])
_decl("medius_clip_frame_press", i32, [HANDLE, MediusUsage])
_decl("medius_clip_frame_release", i32, [HANDLE, MediusUsage])
_decl("medius_clip_frame_force_release", i32, [HANDLE, MediusUsage])
for _kind in ("frame", "builder"):
    _decl(f"medius_clip_{_kind}_move_stick", i32, [HANDLE, u8, i32, i32])
    _decl(f"medius_clip_{_kind}_move_trigger", i32, [HANDLE, u8, i32])
    _decl(f"medius_clip_{_kind}_move_gyro", i32, [HANDLE, i32, i32, i32])
    _decl(f"medius_clip_{_kind}_move_accel", i32, [HANDLE, i32, i32, i32])
    _decl(f"medius_clip_{_kind}_move_finger", i32, [HANDLE, u8, u16, u16])
    _decl(f"medius_clip_{_kind}_output", i32, [HANDLE, MediusOutputTarget, MediusOutputValue])
    _decl(f"medius_clip_{_kind}_release_output", i32, [HANDLE, MediusOutputTarget])
_decl("medius_clip_frame_raw", i32, [HANDLE, u8, u8, ctypes.POINTER(u8), usize])
_decl("medius_clip_frame_transfer", i32, [HANDLE, u8, MediusSetup, ctypes.POINTER(u8), usize])
_decl("medius_clip_frame_byte_len", usize, [HANDLE])
_decl("medius_clip_builder_new", HANDLE, [])
_decl("medius_clip_builder_free", None, [HANDLE])
_decl("medius_clip_builder_clear", i32, [HANDLE])
_decl("medius_clip_builder_byte_len", usize, [HANDLE])
_decl("medius_clip_builder_gap", i32, [HANDLE, u16])
_decl("medius_clip_builder_move", i32, [HANDLE, i16, i16])
_decl("medius_clip_builder_wheel", i32, [HANDLE, i16])
_decl("medius_clip_builder_pan", i32, [HANDLE, i16])
_decl("medius_clip_builder_press", i32, [HANDLE, MediusUsage])
_decl("medius_clip_builder_release", i32, [HANDLE, MediusUsage])
_decl("medius_clip_builder_force_release", i32, [HANDLE, MediusUsage])
_decl("medius_clip_builder_edge", i32, [HANDLE, MediusUsage, u8])
_decl("medius_clip_builder_raw", i32, [HANDLE, u8, u8, ctypes.POINTER(u8), usize])
_decl("medius_clip_builder_transfer", i32, [HANDLE, u8, MediusSetup, ctypes.POINTER(u8), usize])
_decl("medius_clip_builder_frame", i32, [HANDLE, HANDLE])
_decl("medius_device_clip", i32, [HANDLE, PHANDLE])
_decl("medius_clip_free", None, [HANDLE])
_decl("medius_clip_append", i32, [HANDLE, HANDLE])
_decl("medius_clip_set_autolock", i32, [HANDLE, u16])
_decl("medius_clip_set_loop", i32, [HANDLE, u8])
_decl("medius_clip_set_retain", i32, [HANDLE, u8])
_decl("medius_clip_set_ride", i32, [HANDLE, u8])
_decl("medius_clip_bind", i32, [HANDLE, MediusClipTrigger])
_decl("medius_clip_unbind", i32, [HANDLE, MediusClipSource, u8])
_decl("medius_clip_unbind_past", i32, [HANDLE, MediusClipSource, u8, i32])
_decl("medius_clip_bind_packet", i32, [HANDLE, ctypes.POINTER(MediusClipPacketTrigger)])
_decl("medius_clip_unbind_packet", i32, [HANDLE, ctypes.POINTER(MediusClipPacketTrigger)])
_decl("medius_clip_clear_triggers", i32, [HANDLE])
_decl("medius_clip_start", i32, [HANDLE])
_decl("medius_clip_stop", i32, [HANDLE])
_decl("medius_clip_pause", i32, [HANDLE])
_decl("medius_clip_resume", i32, [HANDLE])
_decl("medius_clip_restart", i32, [HANDLE])
_decl("medius_clip_toggle", i32, [HANDLE])
_decl("medius_clip_clear", i32, [HANDLE])
_decl("medius_clip_finalize", i32, [HANDLE])
_decl("medius_clip_lost", c_bool, [HANDLE])
_decl("medius_clip_query_status", i32, [HANDLE, ctypes.POINTER(MediusClipStatus)])
_decl("medius_clip_query_config", i32, [HANDLE, ctypes.POINTER(MediusClipSettings)])

UPDATE_PROGRESS_CB = ctypes.CFUNCTYPE(None, ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t)
_decl("medius_device_firmware_info", i32, [HANDLE, ctypes.POINTER(MediusFirmwareInfo)])
_decl(
    "medius_device_stage_firmware",
    i32,
    [HANDLE, u8, ctypes.POINTER(u8), ctypes.c_size_t, UPDATE_PROGRESS_CB, ctypes.c_void_p],
)
_decl("medius_device_abort_update", i32, [HANDLE, u8])
_decl("medius_device_activate_firmware", i32, [HANDLE])
_decl(
    "medius_device_update_firmware",
    i32,
    [HANDLE, u8, ctypes.POINTER(u8), ctypes.c_size_t, UPDATE_PROGRESS_CB, ctypes.c_void_p],
)
_decl("medius_device_wait_firmware_confirmed", i32, [HANDLE, ctypes.POINTER(MediusFirmwareInfo)])

HAS_MOCK = _decl("medius_mock_new", HANDLE, [], optional=True) is not None
if HAS_MOCK:
    _decl("medius_mock_clone", HANDLE, [HANDLE])
    _decl("medius_mock_free", None, [HANDLE])
    _decl("medius_mock_set_version", None, [HANDLE, MediusVersion])
    _decl("medius_mock_set_health", None, [HANDLE, MediusHealth])
    _decl("medius_mock_set_device_info", None, [HANDLE, MediusDeviceInfo])
    _decl("medius_mock_set_caps", None, [HANDLE, MediusCaps])
    _decl("medius_mock_set_mouse_caps", None, [HANDLE, MediusMouseCaps])
    _decl("medius_mock_set_kbd_caps", None, [HANDLE, MediusKbdCaps])
    _decl("medius_mock_set_pad_caps", None, [HANDLE, MediusPadCaps])
    _decl("medius_mock_set_rate", None, [HANDLE, MediusRate])
    _decl("medius_mock_set_stats", None, [HANDLE, MediusStats])
    _decl("medius_mock_set_locks", None, [HANDLE, MediusLocks])
    _decl("medius_mock_set_catch_state", None, [HANDLE, MediusCatchState])
    _decl("medius_mock_set_imperfect_status", None, [HANDLE, MediusImperfectStatus])
    _decl("medius_mock_set_transfer_reply", None, [HANDLE, u8, u8, ctypes.POINTER(u8), usize])
    _decl("medius_mock_set_advertised_hz", None, [HANDLE, u16])
    _decl("medius_mock_set_movement_riding", None, [HANDLE, c_bool, u32])
    _decl("medius_mock_set_bearing", None, [HANDLE, u16, u8])
    _decl("medius_mock_set_emit_pace", None, [HANDLE, u8, u16, u16])
    _decl("medius_mock_set_render", None, [HANDLE, u8, c_bool, c_bool])
    _decl("medius_mock_set_spread_learned", None, [HANDLE, u32])
    _decl("medius_mock_set_clip_status", None, [HANDLE, MediusClipStatus])
    _decl("medius_mock_set_clip_settings", None, [HANDLE, MediusClipSettings])
    _decl("medius_mock_set_clip_triggers", None, [HANDLE, MediusClipTriggers])
    _decl(
        "medius_mock_clip_packet",
        c_bool,
        [HANDLE, u8, u16, u8, ctypes.POINTER(u8), usize, ctypes.POINTER(u8), ctypes.POINTER(c_bool)],
    )
    _decl("medius_mock_restart", None, [HANDLE])
    _decl("medius_mock_link_lost", None, [HANDLE])
    _decl("medius_mock_detach", None, [HANDLE])
    _decl("medius_mock_attach", None, [HANDLE])
    _decl("medius_mock_silent", None, [HANDLE])
    _decl("medius_mock_refuse_next_activate", None, [HANDLE, u8])
    _decl("medius_mock_reboot_after_activate", None, [HANDLE, u32, u32])
    _decl("medius_mock_push_raw", None, [HANDLE, ctypes.POINTER(u8), usize])
    _decl("medius_mock_push_log", None, [HANDLE, u8, ctypes.c_char_p])
    _decl("medius_mock_push_motion", None, [HANDLE, u8, u32, MediusMotionEvent])
    _decl("medius_mock_push_usages", None, [HANDLE, u8, u32, ctypes.POINTER(MediusUsageEvent)])
    _decl(
        "medius_mock_push_traffic",
        None,
        [HANDLE, u8, u32, u8, ctypes.POINTER(MediusTrafficEvent)],
    )
    _decl("medius_mock_push_pad_axes", None, [HANDLE, u8, u32, MediusPadAxisEvent])
    _decl("medius_mock_push_pad_motion", None, [HANDLE, u8, u32, MediusPadMotionEvent])
    _decl("medius_mock_push_pad_touch", None, [HANDLE, u8, u32, MediusPadTouchEvent])
    _decl("medius_mock_push_pad_output", None, [HANDLE, u8, u32, MediusPadOutputEvent])
    _decl("medius_mock_recorded", usize, [HANDLE])
    _decl("medius_mock_saw", c_bool, [HANDLE, u8])
    _decl("medius_mock_clear_recorded", None, [HANDLE])
    _decl(
        "medius_mock_recorded_frame",
        usize,
        [HANDLE, usize, ctypes.POINTER(u8), ctypes.POINTER(u8), ctypes.POINTER(u8), usize],
    )
    _decl("medius_device_with_mock", i32, [HANDLE, PHANDLE])
    _decl("medius_device_open_mock", i32, [HANDLE, PHANDLE])
    _decl("medius_device_open_mock_for_update", i32, [HANDLE, PHANDLE])
