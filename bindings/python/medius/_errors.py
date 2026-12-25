"""Error type and the status-to-exception check."""

from __future__ import annotations

import ctypes

from . import _native
from ._enums import Status


class MediusError(Exception):
    """A failed medius_capi call carrying the Status, last error text, and proto_ver byte."""

    def __init__(self, status, message="", proto_ver=0):
        self.status = status
        self.message = message
        self.proto_ver = proto_ver
        name = status.name if isinstance(status, Status) else str(status)
        super().__init__("{}: {}".format(name, message) if message else name)


class IoError(MediusError):
    pass


class NotFoundError(MediusError):
    pass


class NoReplyError(MediusError):
    pass


class BadProtoVerError(MediusError):
    pass


class QueryTimeoutError(MediusError):
    pass


class DisconnectedError(MediusError):
    pass


class FrameTooLongError(MediusError):
    pass


class UpdateError(MediusError):
    """An update op the box refused, or a confirm that ran out of time.

    `op` is the op (0 begin, 1 data, 2 end, 3 abort, 4 activate), `update_status` the box's status
    byte for it (0x1B: a chip on probation) and `arg` its argument. A confirm that runs out of time
    gives op 0 and 0x1B: the refusal the next update would meet. All three are `None` when the
    library raised it without a detail.
    """

    def __init__(self, status, message="", proto_ver=0, op=None, update_status=None, arg=None):
        super().__init__(status, message, proto_ver)
        self.op = op
        self.update_status = update_status
        self.arg = arg


class InvalidArgError(MediusError):
    pass


class PanicError(MediusError):
    pass


class CatchTableFullError(MediusError):
    """The subscription needs more entries than the box's table holds."""


class EmptySubscriptionError(MediusError):
    """A catch subscription with no filters."""


class CaptureNotApplicableError(MediusError):
    """A capture on an input class, which arrives decoded and carries no packet."""


class NotAnInputFilterError(MediusError):
    """A traffic class, a keyboard's lights or what the game sends a pad, passed to `input_events`,
    which decodes only input."""


class WildcardNotInputError(MediusError):
    """`CatchFilter.everything()` passed to `input_events`; it covers traffic too."""


class HalfEdgeInputFilterError(MediusError):
    """An input filter narrowed to one edge of a usage or one sign of an axis; it must cover both."""


class ReservedIdError(MediusError):
    """An exact id equal to the blanket sentinel, which addresses the whole class."""


class RelativeDirectionError(MediusError):
    """`Direction.WITH` / `AGAINST` on a target with no bearing."""


class LockScaleRangeError(MediusError):
    """A lock scale outside `LOCK_SCALE_MIN` ..= `LOCK_SCALE_MAX`."""


class LockScaleUsageError(MediusError):
    """A negative (reversing) lock scale on anything but a mouse axis, stick axis or motion axis:
    only those have two signs to reverse."""


class LockDirectionError(MediusError):
    """`Direction.NEGATIVE` on a trigger, motor or haptic actuator, whose value has no negative
    side."""


class AutolockBlanketError(MediusError):
    """`Blanket.PAD_MOTORS` in a clip's auto-lock scope."""


class ImperfectRequiredError(MediusError):
    """`set_rewrite` or `apply_patch` with the imperfect-clone opt-in off."""


class RewriteMaskLengthError(MediusError):
    """A rewrite rule whose `match` and `mask` are different lengths."""


class RewriteActionClassError(MediusError):
    """A rewrite action invalid for its class (a report-only or control-only action misused)."""


class RewritePayloadTooLargeError(MediusError):
    """A rewrite payload larger than the head the box holds for its class."""


class RewriteTableFullError(MediusError):
    """A rewrite rule added to a table that already holds `REWRITE_MAX_ENTRIES`."""


class RewritePoolFullError(MediusError):
    """A rewrite payload larger than what the other held rules leave of the box's 2048-byte payload
    pool."""


class TransformOpFieldsError(MediusError):
    """A transform with one control as both ends, a swap of two different kinds of control, or a control
    a transform can't take."""


class TransformValueError(MediusError):
    """A transform with no `level` or `amount` where its pair needs one. A transform given one its pair
    doesn't take raises this too."""


class TransformTableFullError(MediusError):
    """A transform added to a table that already holds `TRANSFORM_MAX_ENTRIES`."""


class RawDirectionError(MediusError):
    """A raw injection direction that is neither `Direction.IN` nor `Direction.OUT`."""


class ClipFrameCountError(MediusError):
    """A clip frame with more than `CLIP_EDGES_MAX` edges, `CLIP_RAW_MAX` raw reports, `CLIP_MOVES_MAX`
    pad moves or `CLIP_OUTPUTS_MAX` outputs."""


class ClipFrameTooLongError(MediusError):
    """A clip frame that encodes to more than `CLIP_ENTRY_MAX` bytes."""


class TransferDataError(MediusError):
    """A control transfer, or a clip's, whose data disagrees with its setup packet."""


class TransferTimeoutRangeError(MediusError):
    """A transfer timeout outside 1 to 65535 ms."""


class PortBusyError(MediusError):
    """The control port is open in another process (Linux); the message names each holder."""


class TransferReplyIncompleteError(MediusError):
    """A transfer reply that lost a chunk between the box's chips or on the control link."""


class ClipTriggerError(MediusError):
    """A `ClipTrigger` the box would refuse; the message says why."""


class ClipPacketTriggerError(MediusError):
    """A `ClipPacketTrigger` the box would refuse; the message says why."""


class RewriteMatchTooLongError(MediusError):
    """A rewrite rule with more than 16 match bytes."""


_STATUS_EXC = {
    Status.ERR_IO: IoError,
    Status.ERR_NOT_FOUND: NotFoundError,
    Status.ERR_NO_REPLY: NoReplyError,
    Status.ERR_BAD_PROTO_VER: BadProtoVerError,
    Status.ERR_QUERY_TIMEOUT: QueryTimeoutError,
    Status.ERR_DISCONNECTED: DisconnectedError,
    Status.ERR_FRAME_TOO_LONG: FrameTooLongError,
    Status.ERR_UPDATE: UpdateError,
    Status.ERR_INVALID_ARG: InvalidArgError,
    Status.ERR_PANIC: PanicError,
    Status.ERR_CATCH_TABLE_FULL: CatchTableFullError,
    Status.ERR_EMPTY_SUBSCRIPTION: EmptySubscriptionError,
    Status.ERR_CAPTURE_NOT_APPLICABLE: CaptureNotApplicableError,
    Status.ERR_NOT_AN_INPUT_FILTER: NotAnInputFilterError,
    Status.ERR_WILDCARD_NOT_INPUT: WildcardNotInputError,
    Status.ERR_HALF_EDGE_INPUT_FILTER: HalfEdgeInputFilterError,
    Status.ERR_RESERVED_ID: ReservedIdError,
    Status.ERR_RELATIVE_DIRECTION: RelativeDirectionError,
    Status.ERR_LOCK_SCALE_RANGE: LockScaleRangeError,
    Status.ERR_LOCK_SCALE_USAGE: LockScaleUsageError,
    Status.ERR_IMPERFECT_REQUIRED: ImperfectRequiredError,
    Status.ERR_REWRITE_MASK_LENGTH: RewriteMaskLengthError,
    Status.ERR_REWRITE_ACTION_CLASS: RewriteActionClassError,
    Status.ERR_REWRITE_PAYLOAD_TOO_LARGE: RewritePayloadTooLargeError,
    Status.ERR_REWRITE_TABLE_FULL: RewriteTableFullError,
    Status.ERR_TRANSFORM_OP_FIELDS: TransformOpFieldsError,
    Status.ERR_TRANSFORM_TABLE_FULL: TransformTableFullError,
    Status.ERR_RAW_DIRECTION: RawDirectionError,
    Status.ERR_CLIP_FRAME_COUNT: ClipFrameCountError,
    Status.ERR_CLIP_FRAME_TOO_LONG: ClipFrameTooLongError,
    Status.ERR_TRANSFER_DATA: TransferDataError,
    Status.ERR_CLIP_PACKET_TRIGGER: ClipPacketTriggerError,
    Status.ERR_REWRITE_MATCH_TOO_LONG: RewriteMatchTooLongError,
    Status.ERR_REWRITE_POOL_FULL: RewritePoolFullError,
    Status.ERR_TRANSFER_TIMEOUT_RANGE: TransferTimeoutRangeError,
    Status.ERR_TRANSFER_REPLY_INCOMPLETE: TransferReplyIncompleteError,
    Status.ERR_PORT_BUSY: PortBusyError,
    Status.ERR_TRANSFORM_VALUE: TransformValueError,
    Status.ERR_LOCK_DIRECTION: LockDirectionError,
    Status.ERR_AUTOLOCK_BLANKET: AutolockBlanketError,
    Status.ERR_CLIP_TRIGGER: ClipTriggerError,
}


def last_error_message():
    cap = 256
    buf = ctypes.create_string_buffer(cap)
    full = _native.lib.medius_last_error_message(buf, cap)
    if full >= cap:
        cap = full + 1
        buf = ctypes.create_string_buffer(cap)
        _native.lib.medius_last_error_message(buf, cap)
    return buf.value.decode("utf-8", "replace")


def check(status):
    """Raise the matching `MediusError` subclass when `status` is not OK."""
    try:
        st = Status(status)
    except ValueError:
        st = Status.ERR_UNKNOWN
    if st == Status.OK:
        return
    message = last_error_message()
    proto = int(_native.lib.medius_last_error_proto_ver())
    if st == Status.ERR_UPDATE:
        u = _native.MediusUpdateError()
        if _native.lib.medius_last_error_update(ctypes.byref(u)):
            raise UpdateError(st, message, proto, int(u.op), int(u.status), int(u.arg))
    raise _STATUS_EXC.get(st, MediusError)(st, message, proto)
