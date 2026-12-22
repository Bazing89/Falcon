"""Messages of the Falcon extension of the API (board_commands.proto, FalconMoveItems and FalconRotateItems), which kipy does not ship."""

from google.protobuf import descriptor_pb2, descriptor_pool, message_factory
from google.protobuf.any_pb2 import Any  # noqa: F401  (registers google/protobuf/any.proto)
from kipy.proto.common.commands import editor_commands_pb2  # noqa: F401
from kipy.proto.board import board_types_pb2  # noqa: F401
from kipy.proto.common.types import base_types_pb2  # noqa: F401

_FILE = "falcon/board_extension.proto"
_PACKAGE = "kiapi.board.commands"
_MESSAGE, _ENUM, _BOOL, _INT32, _DOUBLE, _STRING = (
    descriptor_pb2.FieldDescriptorProto.TYPE_MESSAGE,
    descriptor_pb2.FieldDescriptorProto.TYPE_ENUM,
    descriptor_pb2.FieldDescriptorProto.TYPE_BOOL,
    descriptor_pb2.FieldDescriptorProto.TYPE_INT32,
    descriptor_pb2.FieldDescriptorProto.TYPE_DOUBLE,
    descriptor_pb2.FieldDescriptorProto.TYPE_STRING,
)
_OPTIONAL, _REPEATED = descriptor_pb2.FieldDescriptorProto.LABEL_OPTIONAL, descriptor_pb2.FieldDescriptorProto.LABEL_REPEATED


def _field(message, name, number, kind, type_name, label=_OPTIONAL):
    field = message.field.add()
    field.name, field.number, field.type, field.label = name, number, kind, label
    if type_name:
        field.type_name = type_name


def _build():
    pool = descriptor_pool.Default()
    try:
        pool.FindMessageTypeByName(f"{_PACKAGE}.FalconMoveItems")
    except KeyError:
        proto = descriptor_pb2.FileDescriptorProto()
        proto.name, proto.package, proto.syntax = _FILE, _PACKAGE, "proto3"
        proto.dependency.extend(
            ["common/types/base_types.proto", "common/commands/editor_commands.proto", "google/protobuf/any.proto", "board/board_types.proto"]
        )
        request = proto.message_type.add()
        request.name = "FalconMoveItems"
        _field(request, "header", 1, _MESSAGE, ".kiapi.common.types.ItemHeader")
        _field(request, "items", 2, _MESSAGE, ".kiapi.common.types.KIID", _REPEATED)
        _field(request, "delta", 3, _MESSAGE, ".kiapi.common.types.Vector2")
        rotate = proto.message_type.add()
        rotate.name = "FalconRotateItems"
        _field(rotate, "header", 1, _MESSAGE, ".kiapi.common.types.ItemHeader")
        _field(rotate, "items", 2, _MESSAGE, ".kiapi.common.types.KIID", _REPEATED)
        _field(rotate, "center", 3, _MESSAGE, ".kiapi.common.types.Vector2")
        _field(rotate, "angle", 4, _MESSAGE, ".kiapi.common.types.Angle")
        _field(rotate, "set_orientation", 5, _BOOL, "")
        arcs = proto.message_type.add()
        arcs.name = "FalconGetArcCenters"
        _field(arcs, "header", 1, _MESSAGE, ".kiapi.common.types.ItemHeader")
        arc_center = proto.message_type.add()
        arc_center.name = "FalconArcCenter"
        _field(arc_center, "id", 1, _MESSAGE, ".kiapi.common.types.KIID")
        _field(arc_center, "center", 2, _MESSAGE, ".kiapi.common.types.Vector2")
        arcs_response = proto.message_type.add()
        arcs_response.name = "FalconArcCentersResponse"
        _field(arcs_response, "header", 1, _MESSAGE, ".kiapi.common.types.ItemHeader")
        _field(arcs_response, "arcs", 2, _MESSAGE, f".{_PACKAGE}.FalconArcCenter", _REPEATED)
        fill = proto.message_type.add()
        fill.name = "FalconFillZones"
        _field(fill, "header", 1, _MESSAGE, ".kiapi.common.types.ItemHeader")
        _field(fill, "zones", 2, _MESSAGE, ".kiapi.common.types.KIID", _REPEATED)
        merge = proto.message_type.add()
        merge.name = "FalconMergePrimitives"
        _field(merge, "header", 1, _MESSAGE, ".kiapi.common.types.ItemHeader")
        _field(merge, "pad", 2, _MESSAGE, ".kiapi.common.types.KIID")
        _field(merge, "layer", 3, _ENUM, ".kiapi.board.types.BoardLayer")
        _field(merge, "error_outside", 4, _BOOL, "")
        merged = proto.message_type.add()
        merged.name = "FalconMergePrimitivesResponse"
        _field(merged, "header", 1, _MESSAGE, ".kiapi.common.types.ItemHeader")
        _field(merged, "merged", 2, _MESSAGE, ".kiapi.common.types.PolySet")
        target = proto.message_type.add()
        target.name = "FalconTarget"
        _field(target, "id", 1, _MESSAGE, ".kiapi.common.types.KIID")
        _field(target, "shape", 2, _INT32, "")
        _field(target, "position", 3, _MESSAGE, ".kiapi.common.types.Vector2")
        _field(target, "size", 4, _INT32, "")
        _field(target, "width", 5, _INT32, "")
        _field(target, "layer", 6, _ENUM, ".kiapi.board.types.BoardLayer")
        _field(target, "locked", 7, _BOOL, "")
        result = proto.message_type.add()
        result.name = "FalconItemMoveResult"
        _field(result, "status", 1, _MESSAGE, ".kiapi.common.commands.ItemStatus")
        _field(result, "item", 2, _MESSAGE, ".google.protobuf.Any")
        response = proto.message_type.add()
        response.name = "FalconMoveItemsResponse"
        _field(response, "header", 1, _MESSAGE, ".kiapi.common.types.ItemHeader")
        _field(response, "status", 2, _ENUM, ".kiapi.common.types.ItemRequestStatus")
        _field(response, "moved_items", 3, _MESSAGE, f".{_PACKAGE}.FalconItemMoveResult", _REPEATED)
        teardrop = proto.message_type.add()
        teardrop.name = "FalconPadTeardropSettings"
        _field(teardrop, "mode", 1, _INT32, "")
        _field(teardrop, "curved_edges", 2, _BOOL, "")
        _field(teardrop, "allow_multiple_track_segments", 3, _BOOL, "")
        _field(teardrop, "prefer_zone_connection", 4, _BOOL, "")
        _field(teardrop, "max_length", 5, _MESSAGE, ".kiapi.common.types.Distance")
        _field(teardrop, "max_width", 6, _MESSAGE, ".kiapi.common.types.Distance")
        _field(teardrop, "best_length_ratio", 7, _DOUBLE, "")
        _field(teardrop, "best_width_ratio", 8, _DOUBLE, "")
        _field(teardrop, "max_track_width_ratio", 9, _DOUBLE, "")
        query = proto.message_type.add()
        query.name = "FalconQuery"
        _field(query, "header", 1, _MESSAGE, ".kiapi.common.types.ItemHeader")
        _field(query, "name", 2, _STRING, "")
        _field(query, "arguments", 3, _STRING, "")
        answer = proto.message_type.add()
        answer.name = "FalconQueryResponse"
        _field(answer, "header", 1, _MESSAGE, ".kiapi.common.types.ItemHeader")
        _field(answer, "result", 2, _STRING, "")
        export_dsn = proto.message_type.add()
        export_dsn.name = "FalconExportSpecctraDsn"
        _field(export_dsn, "header", 1, _MESSAGE, ".kiapi.common.types.ItemHeader")
        _field(export_dsn, "path", 2, _STRING, "")
        dsn = proto.message_type.add()
        dsn.name = "FalconSpecctraDsnResponse"
        _field(dsn, "header", 1, _MESSAGE, ".kiapi.common.types.ItemHeader")
        _field(dsn, "text", 2, _STRING, "")
        import_ses = proto.message_type.add()
        import_ses.name = "FalconImportSpecctraSession"
        _field(import_ses, "header", 1, _MESSAGE, ".kiapi.common.types.ItemHeader")
        _field(import_ses, "text", 2, _STRING, "")
        settings = proto.message_type.add()
        settings.name = "FalconSetItemSettings"
        _field(settings, "header", 1, _MESSAGE, ".kiapi.common.types.ItemHeader")
        _field(settings, "item", 2, _MESSAGE, ".kiapi.common.types.KIID")
        _field(settings, "text_box", 3, _MESSAGE, f".{_PACKAGE}.FalconTextBoxSettings")
        _field(settings, "dimension_units", 4, _ENUM, ".kiapi.board.types.DimensionUnit")
        text_box = proto.message_type.add()
        text_box.name = "FalconTextBoxSettings"
        _field(text_box, "border_enabled", 1, _BOOL, "")
        for number, name in enumerate(("border_width", "margin_left", "margin_top", "margin_right", "margin_bottom"), start=2):
            _field(text_box, name, number, _MESSAGE, ".kiapi.common.types.Distance")
        save = proto.message_type.add()
        save.name = "FalconCheckedSave"
        _field(save, "document", 1, _MESSAGE, ".kiapi.common.types.DocumentSpecifier")
        _field(save, "expected_rules", 2, _STRING, "")
        _field(save, "refill", 3, _BOOL, "")
        command = proto.message_type.add()
        command.name = "FalconCommand"
        _field(command, "header", 1, _MESSAGE, ".kiapi.common.types.ItemHeader")
        _field(command, "name", 2, _STRING, "")
        _field(command, "arguments", 3, _STRING, "")
        point = proto.message_type.add()
        point.name = "FalconReferencePointPosition"
        _field(point, "position", 3, _MESSAGE, ".kiapi.common.types.Vector2")
        pool.Add(proto)
    names = ("FalconMoveItems", "FalconMoveItemsResponse", "FalconRotateItems", "FalconGetArcCenters", "FalconArcCentersResponse", "FalconMergePrimitives", "FalconMergePrimitivesResponse", "FalconFillZones", "FalconPadTeardropSettings", "FalconQuery", "FalconQueryResponse", "FalconExportSpecctraDsn", "FalconSpecctraDsnResponse", "FalconImportSpecctraSession", "FalconTarget", "FalconSetItemSettings", "FalconReferencePointPosition", "FalconCommand", "FalconCheckedSave")
    return [message_factory.GetMessageClass(pool.FindMessageTypeByName(f"{_PACKAGE}.{name}")) for name in names]


FalconMoveItems, FalconMoveItemsResponse, FalconRotateItems, FalconGetArcCenters, FalconArcCentersResponse, FalconMergePrimitives, FalconMergePrimitivesResponse, FalconFillZones, FalconPadTeardropSettings, FalconQuery, FalconQueryResponse, FalconExportSpecctraDsn, FalconSpecctraDsnResponse, FalconImportSpecctraSession, FalconTarget, FalconSetItemSettings, FalconReferencePointPosition, FalconCommand, FalconCheckedSave = _build()
