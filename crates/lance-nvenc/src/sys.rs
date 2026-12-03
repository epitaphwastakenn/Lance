// This copyright notice applies to this header file only:
// Copyright (c) 2010-2026 NVIDIA Corporation
// Permission is hereby granted, free of charge, to any person
// obtaining a copy of this software and associated documentation
// files (the "Software"), to deal in the Software without
// restriction, including without limitation the rights to use,
// copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the software, and to permit persons to whom the
// software is furnished to do so, subject to the following
// conditions:
// The above copyright notice and this permission notice shall be
// included in all copies or substantial portions of the Software.
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
// EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES
// OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
// NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
// HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
// WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
// FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR
// OTHER DEALINGS IN THE SOFTWARE.

#![allow(dead_code, non_camel_case_types, non_snake_case, non_upper_case_globals, clippy::all)]

pub const NVENCAPI_MAJOR_VERSION: u32 = 13;
pub const NVENCAPI_MINOR_VERSION: u32 = 1;
pub const NVENCAPI_VERSION: u32 = 0x0100000D;
pub const NVENC_INFINITE_GOPLENGTH: u32 = 0xffffffff;
pub const MAX_NUM_VIEWS_MINUS_1: u32 = 7;
pub const MAX_NUM_CLOCK_TS: u32 = 3;
pub const MULTIVIEW_MAX_NUM_REF_DISPLAY: u32 = 32;
pub const NV_MAX_TILE_COLS_AV1: u32 = 64;
pub const NV_MAX_TILE_ROWS_AV1: u32 = 64;
pub const NV_ENC_CAPS_PARAM_VER: u32 = 0x7101000D;
pub const NV_ENC_RESTORE_ENCODER_STATE_PARAMS_VER: u32 = 0x7102000D;
pub const NV_ENC_OUTPUT_STATS_BLOCK_VER: u32 = 0x7101000D;
pub const NV_ENC_OUTPUT_STATS_ROW_VER: u32 = 0x7101000D;
pub const NV_ENC_ENCODE_OUT_PARAMS_VER: u32 = 0x7101000D;
pub const NV_ENC_LOOKAHEAD_PIC_PARAMS_VER: u32 = 0x7102000D;
pub const NV_ENC_CREATE_INPUT_BUFFER_VER: u32 = 0x7102000D;
pub const NV_ENC_CREATE_BITSTREAM_BUFFER_VER: u32 = 0x7101000D;
pub const NV_ENC_CREATE_MV_BUFFER_VER: u32 = 0x7102000D;
pub const NV_ENC_RC_PARAMS_VER: u32 = 0x7101000D;
pub const NV_ENC_CONFIG_VER: u32 = 0xF109000D;
pub const NV_ENC_INITIALIZE_PARAMS_VER: u32 = 0xF107000D;
pub const NV_ENC_RECONFIGURE_PARAMS_VER: u32 = 0xF102000D;
pub const NV_ENC_PRESET_CONFIG_VER: u32 = 0xF105000D;
pub const NV_ENC_PIC_PARAMS_MVC_VER: u32 = 0x7101000D;
pub const NV_ENC_PIC_PARAMS_VER: u32 = 0xF107000D;
pub const NV_ENC_MEONLY_PARAMS_VER: u32 = 0x7104000D;
pub const NV_ENC_LOCK_BITSTREAM_VER: u32 = 0xF102000D;
pub const NV_ENC_LOCK_INPUT_BUFFER_VER: u32 = 0x7101000D;
pub const NV_ENC_MAP_INPUT_RESOURCE_VER: u32 = 0x7104000D;
pub const NV_ENC_FENCE_POINT_D3D12_VER: u32 = 0x7101000D;
pub const NV_ENC_INPUT_RESOURCE_D3D12_VER: u32 = 0x7101000D;
pub const NV_ENC_OUTPUT_RESOURCE_D3D12_VER: u32 = 0x7101000D;
pub const NV_ENC_REGISTER_RESOURCE_VER: u32 = 0x7105000D;
pub const NV_ENC_STAT_VER: u32 = 0x7102000D;
pub const NV_ENC_SEQUENCE_PARAM_PAYLOAD_VER: u32 = 0x7101000D;
pub const NV_ENC_EVENT_PARAMS_VER: u32 = 0x7102000D;
pub const NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS_VER: u32 = 0x7101000D;
pub const NV_ENCODE_API_FUNCTION_LIST_VER: u32 = 0x7102000D;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct GUID {
    pub Data1: u32,
    pub Data2: u16,
    pub Data3: u16,
    pub Data4: [u8; 8],
}
pub type _GUID = GUID;
pub type LPGUID = *mut GUID;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NVENC_RECT {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}
pub type _NVENC_RECT = NVENC_RECT;
pub type NV_ENC_INPUT_PTR = *mut ::core::ffi::c_void;
pub type NV_ENC_OUTPUT_PTR = *mut ::core::ffi::c_void;
pub type NV_ENC_REGISTERED_PTR = *mut ::core::ffi::c_void;
pub type NV_ENC_CUSTREAM_PTR = *mut ::core::ffi::c_void;
pub const NV_ENC_PARAMS_FRAME_FIELD_MODE_FRAME: NV_ENC_PARAMS_FRAME_FIELD_MODE = 1;
pub const NV_ENC_PARAMS_FRAME_FIELD_MODE_FIELD: NV_ENC_PARAMS_FRAME_FIELD_MODE = 2;
pub type NV_ENC_PARAMS_FRAME_FIELD_MODE = i32;
pub type _NV_ENC_PARAMS_FRAME_FIELD_MODE = NV_ENC_PARAMS_FRAME_FIELD_MODE;
pub const NV_ENC_PARAMS_RC_CONSTQP: NV_ENC_PARAMS_RC_MODE = 0;
pub const NV_ENC_PARAMS_RC_VBR: NV_ENC_PARAMS_RC_MODE = 1;
pub const NV_ENC_PARAMS_RC_CBR: NV_ENC_PARAMS_RC_MODE = 2;
pub type NV_ENC_PARAMS_RC_MODE = i32;
pub type _NV_ENC_PARAMS_RC_MODE = NV_ENC_PARAMS_RC_MODE;
pub const NV_ENC_MULTI_PASS_DISABLED: NV_ENC_MULTI_PASS = 0;
pub const NV_ENC_TWO_PASS_QUARTER_RESOLUTION: NV_ENC_MULTI_PASS = 1;
pub const NV_ENC_TWO_PASS_FULL_RESOLUTION: NV_ENC_MULTI_PASS = 2;
pub type NV_ENC_MULTI_PASS = i32;
pub type _NV_ENC_MULTI_PASS = NV_ENC_MULTI_PASS;
pub const NV_ENC_STATE_RESTORE_FULL: NV_ENC_STATE_RESTORE_TYPE = 1;
pub const NV_ENC_STATE_RESTORE_RATE_CONTROL: NV_ENC_STATE_RESTORE_TYPE = 2;
pub const NV_ENC_STATE_RESTORE_ENCODE: NV_ENC_STATE_RESTORE_TYPE = 3;
pub type NV_ENC_STATE_RESTORE_TYPE = i32;
pub type _NV_ENC_STATE_RESTORE_TYPE = NV_ENC_STATE_RESTORE_TYPE;
pub const NV_ENC_OUTPUT_STATS_NONE: NV_ENC_OUTPUT_STATS_LEVEL = 0;
pub const NV_ENC_OUTPUT_STATS_BLOCK_LEVEL: NV_ENC_OUTPUT_STATS_LEVEL = 1;
pub const NV_ENC_OUTPUT_STATS_ROW_LEVEL: NV_ENC_OUTPUT_STATS_LEVEL = 2;
pub type NV_ENC_OUTPUT_STATS_LEVEL = i32;
pub type _NV_ENC_OUTPUT_STATS_LEVEL = NV_ENC_OUTPUT_STATS_LEVEL;
pub const NV_ENC_EMPHASIS_MAP_LEVEL_0: NV_ENC_EMPHASIS_MAP_LEVEL = 0;
pub const NV_ENC_EMPHASIS_MAP_LEVEL_1: NV_ENC_EMPHASIS_MAP_LEVEL = 1;
pub const NV_ENC_EMPHASIS_MAP_LEVEL_2: NV_ENC_EMPHASIS_MAP_LEVEL = 2;
pub const NV_ENC_EMPHASIS_MAP_LEVEL_3: NV_ENC_EMPHASIS_MAP_LEVEL = 3;
pub const NV_ENC_EMPHASIS_MAP_LEVEL_4: NV_ENC_EMPHASIS_MAP_LEVEL = 4;
pub const NV_ENC_EMPHASIS_MAP_LEVEL_5: NV_ENC_EMPHASIS_MAP_LEVEL = 5;
pub type NV_ENC_EMPHASIS_MAP_LEVEL = i32;
pub type _NV_ENC_EMPHASIS_MAP_LEVEL = NV_ENC_EMPHASIS_MAP_LEVEL;
pub const NV_ENC_QP_MAP_DISABLED: NV_ENC_QP_MAP_MODE = 0;
pub const NV_ENC_QP_MAP_EMPHASIS: NV_ENC_QP_MAP_MODE = 1;
pub const NV_ENC_QP_MAP_DELTA: NV_ENC_QP_MAP_MODE = 2;
pub const NV_ENC_QP_MAP: NV_ENC_QP_MAP_MODE = 3;
pub type NV_ENC_QP_MAP_MODE = i32;
pub type _NV_ENC_QP_MAP_MODE = NV_ENC_QP_MAP_MODE;
pub const NV_ENC_PIC_STRUCT_FRAME: NV_ENC_PIC_STRUCT = 1;
pub const NV_ENC_PIC_STRUCT_FIELD_TOP_BOTTOM: NV_ENC_PIC_STRUCT = 2;
pub const NV_ENC_PIC_STRUCT_FIELD_BOTTOM_TOP: NV_ENC_PIC_STRUCT = 3;
pub type NV_ENC_PIC_STRUCT = i32;
pub type _NV_ENC_PIC_STRUCT = NV_ENC_PIC_STRUCT;
pub const NV_ENC_PIC_STRUCT_DISPLAY_FRAME: NV_ENC_DISPLAY_PIC_STRUCT = 0;
pub const NV_ENC_PIC_STRUCT_DISPLAY_FIELD_TOP_BOTTOM: NV_ENC_DISPLAY_PIC_STRUCT = 1;
pub const NV_ENC_PIC_STRUCT_DISPLAY_FIELD_BOTTOM_TOP: NV_ENC_DISPLAY_PIC_STRUCT = 2;
pub const NV_ENC_PIC_STRUCT_DISPLAY_FRAME_DOUBLING: NV_ENC_DISPLAY_PIC_STRUCT = 3;
pub const NV_ENC_PIC_STRUCT_DISPLAY_FRAME_TRIPLING: NV_ENC_DISPLAY_PIC_STRUCT = 4;
pub type NV_ENC_DISPLAY_PIC_STRUCT = i32;
pub type _NV_ENC_DISPLAY_PIC_STRUCT = NV_ENC_DISPLAY_PIC_STRUCT;
pub const NV_ENC_PIC_TYPE_P: NV_ENC_PIC_TYPE = 0;
pub const NV_ENC_PIC_TYPE_B: NV_ENC_PIC_TYPE = 1;
pub const NV_ENC_PIC_TYPE_I: NV_ENC_PIC_TYPE = 2;
pub const NV_ENC_PIC_TYPE_IDR: NV_ENC_PIC_TYPE = 3;
pub const NV_ENC_PIC_TYPE_BI: NV_ENC_PIC_TYPE = 4;
pub const NV_ENC_PIC_TYPE_SKIPPED: NV_ENC_PIC_TYPE = 5;
pub const NV_ENC_PIC_TYPE_INTRA_REFRESH: NV_ENC_PIC_TYPE = 6;
pub const NV_ENC_PIC_TYPE_NONREF_P: NV_ENC_PIC_TYPE = 7;
pub const NV_ENC_PIC_TYPE_SWITCH: NV_ENC_PIC_TYPE = 8;
pub const NV_ENC_PIC_TYPE_UNKNOWN: NV_ENC_PIC_TYPE = 255;
pub type NV_ENC_PIC_TYPE = i32;
pub type _NV_ENC_PIC_TYPE = NV_ENC_PIC_TYPE;
pub const NV_ENC_MV_PRECISION_DEFAULT: NV_ENC_MV_PRECISION = 0;
pub const NV_ENC_MV_PRECISION_FULL_PEL: NV_ENC_MV_PRECISION = 1;
pub const NV_ENC_MV_PRECISION_HALF_PEL: NV_ENC_MV_PRECISION = 2;
pub const NV_ENC_MV_PRECISION_QUARTER_PEL: NV_ENC_MV_PRECISION = 3;
pub type NV_ENC_MV_PRECISION = i32;
pub type _NV_ENC_MV_PRECISION = NV_ENC_MV_PRECISION;
pub const NV_ENC_BUFFER_FORMAT_UNDEFINED: NV_ENC_BUFFER_FORMAT = 0;
pub const NV_ENC_BUFFER_FORMAT_NV12: NV_ENC_BUFFER_FORMAT = 1;
pub const NV_ENC_BUFFER_FORMAT_YV12: NV_ENC_BUFFER_FORMAT = 16;
pub const NV_ENC_BUFFER_FORMAT_IYUV: NV_ENC_BUFFER_FORMAT = 256;
pub const NV_ENC_BUFFER_FORMAT_YUV444: NV_ENC_BUFFER_FORMAT = 4096;
pub const NV_ENC_BUFFER_FORMAT_YUV420_10BIT: NV_ENC_BUFFER_FORMAT = 65536;
pub const NV_ENC_BUFFER_FORMAT_YUV444_10BIT: NV_ENC_BUFFER_FORMAT = 1048576;
pub const NV_ENC_BUFFER_FORMAT_ARGB: NV_ENC_BUFFER_FORMAT = 16777216;
pub const NV_ENC_BUFFER_FORMAT_ARGB10: NV_ENC_BUFFER_FORMAT = 33554432;
pub const NV_ENC_BUFFER_FORMAT_AYUV: NV_ENC_BUFFER_FORMAT = 67108864;
pub const NV_ENC_BUFFER_FORMAT_ABGR: NV_ENC_BUFFER_FORMAT = 268435456;
pub const NV_ENC_BUFFER_FORMAT_ABGR10: NV_ENC_BUFFER_FORMAT = 536870912;
pub const NV_ENC_BUFFER_FORMAT_U8: NV_ENC_BUFFER_FORMAT = 1073741824;
pub const NV_ENC_BUFFER_FORMAT_NV16: NV_ENC_BUFFER_FORMAT = 1073741825;
pub const NV_ENC_BUFFER_FORMAT_P210: NV_ENC_BUFFER_FORMAT = 1073741826;
pub type NV_ENC_BUFFER_FORMAT = i32;
pub type _NV_ENC_BUFFER_FORMAT = NV_ENC_BUFFER_FORMAT;
pub const NV_ENC_LEVEL_AUTOSELECT: NV_ENC_LEVEL = 0;
pub const NV_ENC_LEVEL_H264_1: NV_ENC_LEVEL = 10;
pub const NV_ENC_LEVEL_H264_1b: NV_ENC_LEVEL = 9;
pub const NV_ENC_LEVEL_H264_11: NV_ENC_LEVEL = 11;
pub const NV_ENC_LEVEL_H264_12: NV_ENC_LEVEL = 12;
pub const NV_ENC_LEVEL_H264_13: NV_ENC_LEVEL = 13;
pub const NV_ENC_LEVEL_H264_2: NV_ENC_LEVEL = 20;
pub const NV_ENC_LEVEL_H264_21: NV_ENC_LEVEL = 21;
pub const NV_ENC_LEVEL_H264_22: NV_ENC_LEVEL = 22;
pub const NV_ENC_LEVEL_H264_3: NV_ENC_LEVEL = 30;
pub const NV_ENC_LEVEL_H264_31: NV_ENC_LEVEL = 31;
pub const NV_ENC_LEVEL_H264_32: NV_ENC_LEVEL = 32;
pub const NV_ENC_LEVEL_H264_4: NV_ENC_LEVEL = 40;
pub const NV_ENC_LEVEL_H264_41: NV_ENC_LEVEL = 41;
pub const NV_ENC_LEVEL_H264_42: NV_ENC_LEVEL = 42;
pub const NV_ENC_LEVEL_H264_5: NV_ENC_LEVEL = 50;
pub const NV_ENC_LEVEL_H264_51: NV_ENC_LEVEL = 51;
pub const NV_ENC_LEVEL_H264_52: NV_ENC_LEVEL = 52;
pub const NV_ENC_LEVEL_H264_60: NV_ENC_LEVEL = 60;
pub const NV_ENC_LEVEL_H264_61: NV_ENC_LEVEL = 61;
pub const NV_ENC_LEVEL_H264_62: NV_ENC_LEVEL = 62;
pub const NV_ENC_LEVEL_HEVC_1: NV_ENC_LEVEL = 30;
pub const NV_ENC_LEVEL_HEVC_2: NV_ENC_LEVEL = 60;
pub const NV_ENC_LEVEL_HEVC_21: NV_ENC_LEVEL = 63;
pub const NV_ENC_LEVEL_HEVC_3: NV_ENC_LEVEL = 90;
pub const NV_ENC_LEVEL_HEVC_31: NV_ENC_LEVEL = 93;
pub const NV_ENC_LEVEL_HEVC_4: NV_ENC_LEVEL = 120;
pub const NV_ENC_LEVEL_HEVC_41: NV_ENC_LEVEL = 123;
pub const NV_ENC_LEVEL_HEVC_5: NV_ENC_LEVEL = 150;
pub const NV_ENC_LEVEL_HEVC_51: NV_ENC_LEVEL = 153;
pub const NV_ENC_LEVEL_HEVC_52: NV_ENC_LEVEL = 156;
pub const NV_ENC_LEVEL_HEVC_6: NV_ENC_LEVEL = 180;
pub const NV_ENC_LEVEL_HEVC_61: NV_ENC_LEVEL = 183;
pub const NV_ENC_LEVEL_HEVC_62: NV_ENC_LEVEL = 186;
pub const NV_ENC_TIER_HEVC_MAIN: NV_ENC_LEVEL = 0;
pub const NV_ENC_TIER_HEVC_HIGH: NV_ENC_LEVEL = 1;
pub const NV_ENC_LEVEL_AV1_2: NV_ENC_LEVEL = 0;
pub const NV_ENC_LEVEL_AV1_21: NV_ENC_LEVEL = 1;
pub const NV_ENC_LEVEL_AV1_22: NV_ENC_LEVEL = 2;
pub const NV_ENC_LEVEL_AV1_23: NV_ENC_LEVEL = 3;
pub const NV_ENC_LEVEL_AV1_3: NV_ENC_LEVEL = 4;
pub const NV_ENC_LEVEL_AV1_31: NV_ENC_LEVEL = 5;
pub const NV_ENC_LEVEL_AV1_32: NV_ENC_LEVEL = 6;
pub const NV_ENC_LEVEL_AV1_33: NV_ENC_LEVEL = 7;
pub const NV_ENC_LEVEL_AV1_4: NV_ENC_LEVEL = 8;
pub const NV_ENC_LEVEL_AV1_41: NV_ENC_LEVEL = 9;
pub const NV_ENC_LEVEL_AV1_42: NV_ENC_LEVEL = 10;
pub const NV_ENC_LEVEL_AV1_43: NV_ENC_LEVEL = 11;
pub const NV_ENC_LEVEL_AV1_5: NV_ENC_LEVEL = 12;
pub const NV_ENC_LEVEL_AV1_51: NV_ENC_LEVEL = 13;
pub const NV_ENC_LEVEL_AV1_52: NV_ENC_LEVEL = 14;
pub const NV_ENC_LEVEL_AV1_53: NV_ENC_LEVEL = 15;
pub const NV_ENC_LEVEL_AV1_6: NV_ENC_LEVEL = 16;
pub const NV_ENC_LEVEL_AV1_61: NV_ENC_LEVEL = 17;
pub const NV_ENC_LEVEL_AV1_62: NV_ENC_LEVEL = 18;
pub const NV_ENC_LEVEL_AV1_63: NV_ENC_LEVEL = 19;
pub const NV_ENC_LEVEL_AV1_7: NV_ENC_LEVEL = 20;
pub const NV_ENC_LEVEL_AV1_71: NV_ENC_LEVEL = 21;
pub const NV_ENC_LEVEL_AV1_72: NV_ENC_LEVEL = 22;
pub const NV_ENC_LEVEL_AV1_73: NV_ENC_LEVEL = 23;
pub const NV_ENC_LEVEL_AV1_AUTOSELECT: NV_ENC_LEVEL = 24;
pub const NV_ENC_TIER_AV1_0: NV_ENC_LEVEL = 0;
pub const NV_ENC_TIER_AV1_1: NV_ENC_LEVEL = 1;
pub type NV_ENC_LEVEL = i32;
pub type _NV_ENC_LEVEL = NV_ENC_LEVEL;
pub const NV_ENC_SUCCESS: NVENCSTATUS = 0;
pub const NV_ENC_ERR_NO_ENCODE_DEVICE: NVENCSTATUS = 1;
pub const NV_ENC_ERR_UNSUPPORTED_DEVICE: NVENCSTATUS = 2;
pub const NV_ENC_ERR_INVALID_ENCODERDEVICE: NVENCSTATUS = 3;
pub const NV_ENC_ERR_INVALID_DEVICE: NVENCSTATUS = 4;
pub const NV_ENC_ERR_DEVICE_NOT_EXIST: NVENCSTATUS = 5;
pub const NV_ENC_ERR_INVALID_PTR: NVENCSTATUS = 6;
pub const NV_ENC_ERR_INVALID_EVENT: NVENCSTATUS = 7;
pub const NV_ENC_ERR_INVALID_PARAM: NVENCSTATUS = 8;
pub const NV_ENC_ERR_INVALID_CALL: NVENCSTATUS = 9;
pub const NV_ENC_ERR_OUT_OF_MEMORY: NVENCSTATUS = 10;
pub const NV_ENC_ERR_ENCODER_NOT_INITIALIZED: NVENCSTATUS = 11;
pub const NV_ENC_ERR_UNSUPPORTED_PARAM: NVENCSTATUS = 12;
pub const NV_ENC_ERR_LOCK_BUSY: NVENCSTATUS = 13;
pub const NV_ENC_ERR_NOT_ENOUGH_BUFFER: NVENCSTATUS = 14;
pub const NV_ENC_ERR_INVALID_VERSION: NVENCSTATUS = 15;
pub const NV_ENC_ERR_MAP_FAILED: NVENCSTATUS = 16;
pub const NV_ENC_ERR_NEED_MORE_INPUT: NVENCSTATUS = 17;
pub const NV_ENC_ERR_ENCODER_BUSY: NVENCSTATUS = 18;
pub const NV_ENC_ERR_EVENT_NOT_REGISTERD: NVENCSTATUS = 19;
pub const NV_ENC_ERR_GENERIC: NVENCSTATUS = 20;
pub const NV_ENC_ERR_INCOMPATIBLE_CLIENT_KEY: NVENCSTATUS = 21;
pub const NV_ENC_ERR_UNIMPLEMENTED: NVENCSTATUS = 22;
pub const NV_ENC_ERR_RESOURCE_REGISTER_FAILED: NVENCSTATUS = 23;
pub const NV_ENC_ERR_RESOURCE_NOT_REGISTERED: NVENCSTATUS = 24;
pub const NV_ENC_ERR_RESOURCE_NOT_MAPPED: NVENCSTATUS = 25;
pub const NV_ENC_ERR_NEED_MORE_OUTPUT: NVENCSTATUS = 26;
pub type NVENCSTATUS = i32;
pub type _NVENCSTATUS = NVENCSTATUS;
pub const NV_ENC_PIC_FLAG_FORCEINTRA: NV_ENC_PIC_FLAGS = 1;
pub const NV_ENC_PIC_FLAG_FORCEIDR: NV_ENC_PIC_FLAGS = 2;
pub const NV_ENC_PIC_FLAG_OUTPUT_SPSPPS: NV_ENC_PIC_FLAGS = 4;
pub const NV_ENC_PIC_FLAG_EOS: NV_ENC_PIC_FLAGS = 8;
pub const NV_ENC_PIC_FLAG_DISABLE_ENC_STATE_ADVANCE: NV_ENC_PIC_FLAGS = 16;
pub const NV_ENC_PIC_FLAG_OUTPUT_RECON_FRAME: NV_ENC_PIC_FLAGS = 32;
pub const NV_ENC_PIC_FLAG_PREQPDELTAMINQP: NV_ENC_PIC_FLAGS = 64;
pub const NV_ENC_PIC_FLAG_PREQPDELTAMAXQP: NV_ENC_PIC_FLAGS = 128;
pub type NV_ENC_PIC_FLAGS = i32;
pub type _NV_ENC_PIC_FLAGS = NV_ENC_PIC_FLAGS;
pub const NV_ENC_MEMORY_HEAP_AUTOSELECT: NV_ENC_MEMORY_HEAP = 0;
pub const NV_ENC_MEMORY_HEAP_VID: NV_ENC_MEMORY_HEAP = 1;
pub const NV_ENC_MEMORY_HEAP_SYSMEM_CACHED: NV_ENC_MEMORY_HEAP = 2;
pub const NV_ENC_MEMORY_HEAP_SYSMEM_UNCACHED: NV_ENC_MEMORY_HEAP = 3;
pub type NV_ENC_MEMORY_HEAP = i32;
pub type _NV_ENC_MEMORY_HEAP = NV_ENC_MEMORY_HEAP;
pub const NV_ENC_BFRAME_REF_MODE_DISABLED: NV_ENC_BFRAME_REF_MODE = 0;
pub const NV_ENC_BFRAME_REF_MODE_EACH: NV_ENC_BFRAME_REF_MODE = 1;
pub const NV_ENC_BFRAME_REF_MODE_MIDDLE: NV_ENC_BFRAME_REF_MODE = 2;
pub const NV_ENC_BFRAME_REF_MODE_HIERARCHICAL: NV_ENC_BFRAME_REF_MODE = 4;
pub type NV_ENC_BFRAME_REF_MODE = i32;
pub type _NV_ENC_BFRAME_REF_MODE = NV_ENC_BFRAME_REF_MODE;
pub const NV_ENC_H264_ENTROPY_CODING_MODE_AUTOSELECT: NV_ENC_H264_ENTROPY_CODING_MODE = 0;
pub const NV_ENC_H264_ENTROPY_CODING_MODE_CABAC: NV_ENC_H264_ENTROPY_CODING_MODE = 1;
pub const NV_ENC_H264_ENTROPY_CODING_MODE_CAVLC: NV_ENC_H264_ENTROPY_CODING_MODE = 2;
pub type NV_ENC_H264_ENTROPY_CODING_MODE = i32;
pub type _NV_ENC_H264_ENTROPY_CODING_MODE = NV_ENC_H264_ENTROPY_CODING_MODE;
pub const NV_ENC_H264_BDIRECT_MODE_AUTOSELECT: NV_ENC_H264_BDIRECT_MODE = 0;
pub const NV_ENC_H264_BDIRECT_MODE_DISABLE: NV_ENC_H264_BDIRECT_MODE = 1;
pub const NV_ENC_H264_BDIRECT_MODE_TEMPORAL: NV_ENC_H264_BDIRECT_MODE = 2;
pub const NV_ENC_H264_BDIRECT_MODE_SPATIAL: NV_ENC_H264_BDIRECT_MODE = 3;
pub type NV_ENC_H264_BDIRECT_MODE = i32;
pub type _NV_ENC_H264_BDIRECT_MODE = NV_ENC_H264_BDIRECT_MODE;
pub const NV_ENC_H264_FMO_AUTOSELECT: NV_ENC_H264_FMO_MODE = 0;
pub const NV_ENC_H264_FMO_ENABLE: NV_ENC_H264_FMO_MODE = 1;
pub const NV_ENC_H264_FMO_DISABLE: NV_ENC_H264_FMO_MODE = 2;
pub type NV_ENC_H264_FMO_MODE = i32;
pub type _NV_ENC_H264_FMO_MODE = NV_ENC_H264_FMO_MODE;
pub const NV_ENC_H264_ADAPTIVE_TRANSFORM_AUTOSELECT: NV_ENC_H264_ADAPTIVE_TRANSFORM_MODE = 0;
pub const NV_ENC_H264_ADAPTIVE_TRANSFORM_DISABLE: NV_ENC_H264_ADAPTIVE_TRANSFORM_MODE = 1;
pub const NV_ENC_H264_ADAPTIVE_TRANSFORM_ENABLE: NV_ENC_H264_ADAPTIVE_TRANSFORM_MODE = 2;
pub type NV_ENC_H264_ADAPTIVE_TRANSFORM_MODE = i32;
pub type _NV_ENC_H264_ADAPTIVE_TRANSFORM_MODE = NV_ENC_H264_ADAPTIVE_TRANSFORM_MODE;
pub const NV_ENC_STEREO_PACKING_MODE_NONE: NV_ENC_STEREO_PACKING_MODE = 0;
pub const NV_ENC_STEREO_PACKING_MODE_CHECKERBOARD: NV_ENC_STEREO_PACKING_MODE = 1;
pub const NV_ENC_STEREO_PACKING_MODE_COLINTERLEAVE: NV_ENC_STEREO_PACKING_MODE = 2;
pub const NV_ENC_STEREO_PACKING_MODE_ROWINTERLEAVE: NV_ENC_STEREO_PACKING_MODE = 3;
pub const NV_ENC_STEREO_PACKING_MODE_SIDEBYSIDE: NV_ENC_STEREO_PACKING_MODE = 4;
pub const NV_ENC_STEREO_PACKING_MODE_TOPBOTTOM: NV_ENC_STEREO_PACKING_MODE = 5;
pub const NV_ENC_STEREO_PACKING_MODE_FRAMESEQ: NV_ENC_STEREO_PACKING_MODE = 6;
pub type NV_ENC_STEREO_PACKING_MODE = i32;
pub type _NV_ENC_STEREO_PACKING_MODE = NV_ENC_STEREO_PACKING_MODE;
pub const NV_ENC_INPUT_RESOURCE_TYPE_DIRECTX: NV_ENC_INPUT_RESOURCE_TYPE = 0;
pub const NV_ENC_INPUT_RESOURCE_TYPE_CUDADEVICEPTR: NV_ENC_INPUT_RESOURCE_TYPE = 1;
pub const NV_ENC_INPUT_RESOURCE_TYPE_CUDAARRAY: NV_ENC_INPUT_RESOURCE_TYPE = 2;
pub const NV_ENC_INPUT_RESOURCE_TYPE_OPENGL_TEX: NV_ENC_INPUT_RESOURCE_TYPE = 3;
pub type NV_ENC_INPUT_RESOURCE_TYPE = i32;
pub type _NV_ENC_INPUT_RESOURCE_TYPE = NV_ENC_INPUT_RESOURCE_TYPE;
pub const NV_ENC_INPUT_IMAGE: NV_ENC_BUFFER_USAGE = 0;
pub const NV_ENC_OUTPUT_MOTION_VECTOR: NV_ENC_BUFFER_USAGE = 1;
pub const NV_ENC_OUTPUT_BITSTREAM: NV_ENC_BUFFER_USAGE = 2;
pub const NV_ENC_OUTPUT_RECON: NV_ENC_BUFFER_USAGE = 4;
pub type NV_ENC_BUFFER_USAGE = i32;
pub type _NV_ENC_BUFFER_USAGE = NV_ENC_BUFFER_USAGE;
pub const NV_ENC_DEVICE_TYPE_DIRECTX: NV_ENC_DEVICE_TYPE = 0;
pub const NV_ENC_DEVICE_TYPE_CUDA: NV_ENC_DEVICE_TYPE = 1;
pub const NV_ENC_DEVICE_TYPE_OPENGL: NV_ENC_DEVICE_TYPE = 2;
pub type NV_ENC_DEVICE_TYPE = i32;
pub type _NV_ENC_DEVICE_TYPE = NV_ENC_DEVICE_TYPE;
pub const NV_ENC_NUM_REF_FRAMES_AUTOSELECT: NV_ENC_NUM_REF_FRAMES = 0;
pub const NV_ENC_NUM_REF_FRAMES_1: NV_ENC_NUM_REF_FRAMES = 1;
pub const NV_ENC_NUM_REF_FRAMES_2: NV_ENC_NUM_REF_FRAMES = 2;
pub const NV_ENC_NUM_REF_FRAMES_3: NV_ENC_NUM_REF_FRAMES = 3;
pub const NV_ENC_NUM_REF_FRAMES_4: NV_ENC_NUM_REF_FRAMES = 4;
pub const NV_ENC_NUM_REF_FRAMES_5: NV_ENC_NUM_REF_FRAMES = 5;
pub const NV_ENC_NUM_REF_FRAMES_6: NV_ENC_NUM_REF_FRAMES = 6;
pub const NV_ENC_NUM_REF_FRAMES_7: NV_ENC_NUM_REF_FRAMES = 7;
pub type NV_ENC_NUM_REF_FRAMES = i32;
pub type _NV_ENC_NUM_REF_FRAMES = NV_ENC_NUM_REF_FRAMES;
pub const NV_ENC_TEMPORAL_FILTER_LEVEL_0: NV_ENC_TEMPORAL_FILTER_LEVEL = 0;
pub const NV_ENC_TEMPORAL_FILTER_LEVEL_4: NV_ENC_TEMPORAL_FILTER_LEVEL = 4;
pub type NV_ENC_TEMPORAL_FILTER_LEVEL = i32;
pub type _NV_ENC_TEMPORAL_FILTER_LEVEL = NV_ENC_TEMPORAL_FILTER_LEVEL;
pub const NV_ENC_CAPS_NUM_MAX_BFRAMES: NV_ENC_CAPS = 0;
pub const NV_ENC_CAPS_SUPPORTED_RATECONTROL_MODES: NV_ENC_CAPS = 1;
pub const NV_ENC_CAPS_SUPPORT_FIELD_ENCODING: NV_ENC_CAPS = 2;
pub const NV_ENC_CAPS_SUPPORT_MONOCHROME: NV_ENC_CAPS = 3;
pub const NV_ENC_CAPS_SUPPORT_FMO: NV_ENC_CAPS = 4;
pub const NV_ENC_CAPS_SUPPORT_QPELMV: NV_ENC_CAPS = 5;
pub const NV_ENC_CAPS_SUPPORT_BDIRECT_MODE: NV_ENC_CAPS = 6;
pub const NV_ENC_CAPS_SUPPORT_CABAC: NV_ENC_CAPS = 7;
pub const NV_ENC_CAPS_SUPPORT_ADAPTIVE_TRANSFORM: NV_ENC_CAPS = 8;
pub const NV_ENC_CAPS_SUPPORT_STEREO_MVC: NV_ENC_CAPS = 9;
pub const NV_ENC_CAPS_NUM_MAX_TEMPORAL_LAYERS: NV_ENC_CAPS = 10;
pub const NV_ENC_CAPS_SUPPORT_HIERARCHICAL_PFRAMES: NV_ENC_CAPS = 11;
pub const NV_ENC_CAPS_SUPPORT_HIERARCHICAL_BFRAMES: NV_ENC_CAPS = 12;
pub const NV_ENC_CAPS_LEVEL_MAX: NV_ENC_CAPS = 13;
pub const NV_ENC_CAPS_LEVEL_MIN: NV_ENC_CAPS = 14;
pub const NV_ENC_CAPS_SEPARATE_COLOUR_PLANE: NV_ENC_CAPS = 15;
pub const NV_ENC_CAPS_WIDTH_MAX: NV_ENC_CAPS = 16;
pub const NV_ENC_CAPS_HEIGHT_MAX: NV_ENC_CAPS = 17;
pub const NV_ENC_CAPS_SUPPORT_TEMPORAL_SVC: NV_ENC_CAPS = 18;
pub const NV_ENC_CAPS_SUPPORT_DYN_RES_CHANGE: NV_ENC_CAPS = 19;
pub const NV_ENC_CAPS_SUPPORT_DYN_BITRATE_CHANGE: NV_ENC_CAPS = 20;
pub const NV_ENC_CAPS_SUPPORT_DYN_FORCE_CONSTQP: NV_ENC_CAPS = 21;
pub const NV_ENC_CAPS_SUPPORT_DYN_RCMODE_CHANGE: NV_ENC_CAPS = 22;
pub const NV_ENC_CAPS_SUPPORT_SUBFRAME_READBACK: NV_ENC_CAPS = 23;
pub const NV_ENC_CAPS_SUPPORT_CONSTRAINED_ENCODING: NV_ENC_CAPS = 24;
pub const NV_ENC_CAPS_SUPPORT_INTRA_REFRESH: NV_ENC_CAPS = 25;
pub const NV_ENC_CAPS_SUPPORT_CUSTOM_VBV_BUF_SIZE: NV_ENC_CAPS = 26;
pub const NV_ENC_CAPS_SUPPORT_DYNAMIC_SLICE_MODE: NV_ENC_CAPS = 27;
pub const NV_ENC_CAPS_SUPPORT_REF_PIC_INVALIDATION: NV_ENC_CAPS = 28;
pub const NV_ENC_CAPS_PREPROC_SUPPORT: NV_ENC_CAPS = 29;
pub const NV_ENC_CAPS_ASYNC_ENCODE_SUPPORT: NV_ENC_CAPS = 30;
pub const NV_ENC_CAPS_MB_NUM_MAX: NV_ENC_CAPS = 31;
pub const NV_ENC_CAPS_MB_PER_SEC_MAX: NV_ENC_CAPS = 32;
pub const NV_ENC_CAPS_SUPPORT_YUV444_ENCODE: NV_ENC_CAPS = 33;
pub const NV_ENC_CAPS_SUPPORT_LOSSLESS_ENCODE: NV_ENC_CAPS = 34;
pub const NV_ENC_CAPS_SUPPORT_SAO: NV_ENC_CAPS = 35;
pub const NV_ENC_CAPS_SUPPORT_MEONLY_MODE: NV_ENC_CAPS = 36;
pub const NV_ENC_CAPS_SUPPORT_LOOKAHEAD: NV_ENC_CAPS = 37;
pub const NV_ENC_CAPS_SUPPORT_TEMPORAL_AQ: NV_ENC_CAPS = 38;
pub const NV_ENC_CAPS_SUPPORT_10BIT_ENCODE: NV_ENC_CAPS = 39;
pub const NV_ENC_CAPS_NUM_MAX_LTR_FRAMES: NV_ENC_CAPS = 40;
pub const NV_ENC_CAPS_SUPPORT_WEIGHTED_PREDICTION: NV_ENC_CAPS = 41;
pub const NV_ENC_CAPS_DYNAMIC_QUERY_ENCODER_CAPACITY: NV_ENC_CAPS = 42;
pub const NV_ENC_CAPS_SUPPORT_BFRAME_REF_MODE: NV_ENC_CAPS = 43;
pub const NV_ENC_CAPS_SUPPORT_EMPHASIS_LEVEL_MAP: NV_ENC_CAPS = 44;
pub const NV_ENC_CAPS_WIDTH_MIN: NV_ENC_CAPS = 45;
pub const NV_ENC_CAPS_HEIGHT_MIN: NV_ENC_CAPS = 46;
pub const NV_ENC_CAPS_SUPPORT_MULTIPLE_REF_FRAMES: NV_ENC_CAPS = 47;
pub const NV_ENC_CAPS_SUPPORT_ALPHA_LAYER_ENCODING: NV_ENC_CAPS = 48;
pub const NV_ENC_CAPS_NUM_ENCODER_ENGINES: NV_ENC_CAPS = 49;
pub const NV_ENC_CAPS_SINGLE_SLICE_INTRA_REFRESH: NV_ENC_CAPS = 50;
pub const NV_ENC_CAPS_DISABLE_ENC_STATE_ADVANCE: NV_ENC_CAPS = 51;
pub const NV_ENC_CAPS_OUTPUT_RECON_SURFACE: NV_ENC_CAPS = 52;
pub const NV_ENC_CAPS_OUTPUT_BLOCK_STATS: NV_ENC_CAPS = 53;
pub const NV_ENC_CAPS_OUTPUT_ROW_STATS: NV_ENC_CAPS = 54;
pub const NV_ENC_CAPS_SUPPORT_TEMPORAL_FILTER: NV_ENC_CAPS = 55;
pub const NV_ENC_CAPS_SUPPORT_LOOKAHEAD_LEVEL: NV_ENC_CAPS = 56;
pub const NV_ENC_CAPS_SUPPORT_UNIDIRECTIONAL_B: NV_ENC_CAPS = 57;
pub const NV_ENC_CAPS_SUPPORT_MVHEVC_ENCODE: NV_ENC_CAPS = 58;
pub const NV_ENC_CAPS_SUPPORT_YUV422_ENCODE: NV_ENC_CAPS = 59;
pub const NV_ENC_CAPS_EXPOSED_COUNT: NV_ENC_CAPS = 60;
pub type NV_ENC_CAPS = i32;
pub type _NV_ENC_CAPS = NV_ENC_CAPS;
pub const NV_ENC_HEVC_CUSIZE_AUTOSELECT: NV_ENC_HEVC_CUSIZE = 0;
pub const NV_ENC_HEVC_CUSIZE_8x8: NV_ENC_HEVC_CUSIZE = 1;
pub const NV_ENC_HEVC_CUSIZE_16x16: NV_ENC_HEVC_CUSIZE = 2;
pub const NV_ENC_HEVC_CUSIZE_32x32: NV_ENC_HEVC_CUSIZE = 3;
pub const NV_ENC_HEVC_CUSIZE_64x64: NV_ENC_HEVC_CUSIZE = 4;
pub type NV_ENC_HEVC_CUSIZE = i32;
pub type _NV_ENC_HEVC_CUSIZE = NV_ENC_HEVC_CUSIZE;
pub const NV_ENC_AV1_PART_SIZE_AUTOSELECT: NV_ENC_AV1_PART_SIZE = 0;
pub const NV_ENC_AV1_PART_SIZE_4x4: NV_ENC_AV1_PART_SIZE = 1;
pub const NV_ENC_AV1_PART_SIZE_8x8: NV_ENC_AV1_PART_SIZE = 2;
pub const NV_ENC_AV1_PART_SIZE_16x16: NV_ENC_AV1_PART_SIZE = 3;
pub const NV_ENC_AV1_PART_SIZE_32x32: NV_ENC_AV1_PART_SIZE = 4;
pub const NV_ENC_AV1_PART_SIZE_64x64: NV_ENC_AV1_PART_SIZE = 5;
pub type NV_ENC_AV1_PART_SIZE = i32;
pub type _NV_ENC_AV1_PART_SIZE = NV_ENC_AV1_PART_SIZE;
pub const NV_ENC_VUI_VIDEO_FORMAT_COMPONENT: NV_ENC_VUI_VIDEO_FORMAT = 0;
pub const NV_ENC_VUI_VIDEO_FORMAT_PAL: NV_ENC_VUI_VIDEO_FORMAT = 1;
pub const NV_ENC_VUI_VIDEO_FORMAT_NTSC: NV_ENC_VUI_VIDEO_FORMAT = 2;
pub const NV_ENC_VUI_VIDEO_FORMAT_SECAM: NV_ENC_VUI_VIDEO_FORMAT = 3;
pub const NV_ENC_VUI_VIDEO_FORMAT_MAC: NV_ENC_VUI_VIDEO_FORMAT = 4;
pub const NV_ENC_VUI_VIDEO_FORMAT_UNSPECIFIED: NV_ENC_VUI_VIDEO_FORMAT = 5;
pub type NV_ENC_VUI_VIDEO_FORMAT = i32;
pub type _NV_ENC_VUI_VIDEO_FORMAT = NV_ENC_VUI_VIDEO_FORMAT;
pub const NV_ENC_VUI_COLOR_PRIMARIES_UNDEFINED: NV_ENC_VUI_COLOR_PRIMARIES = 0;
pub const NV_ENC_VUI_COLOR_PRIMARIES_BT709: NV_ENC_VUI_COLOR_PRIMARIES = 1;
pub const NV_ENC_VUI_COLOR_PRIMARIES_UNSPECIFIED: NV_ENC_VUI_COLOR_PRIMARIES = 2;
pub const NV_ENC_VUI_COLOR_PRIMARIES_RESERVED: NV_ENC_VUI_COLOR_PRIMARIES = 3;
pub const NV_ENC_VUI_COLOR_PRIMARIES_BT470M: NV_ENC_VUI_COLOR_PRIMARIES = 4;
pub const NV_ENC_VUI_COLOR_PRIMARIES_BT470BG: NV_ENC_VUI_COLOR_PRIMARIES = 5;
pub const NV_ENC_VUI_COLOR_PRIMARIES_SMPTE170M: NV_ENC_VUI_COLOR_PRIMARIES = 6;
pub const NV_ENC_VUI_COLOR_PRIMARIES_SMPTE240M: NV_ENC_VUI_COLOR_PRIMARIES = 7;
pub const NV_ENC_VUI_COLOR_PRIMARIES_FILM: NV_ENC_VUI_COLOR_PRIMARIES = 8;
pub const NV_ENC_VUI_COLOR_PRIMARIES_BT2020: NV_ENC_VUI_COLOR_PRIMARIES = 9;
pub const NV_ENC_VUI_COLOR_PRIMARIES_SMPTE428: NV_ENC_VUI_COLOR_PRIMARIES = 10;
pub const NV_ENC_VUI_COLOR_PRIMARIES_SMPTE431: NV_ENC_VUI_COLOR_PRIMARIES = 11;
pub const NV_ENC_VUI_COLOR_PRIMARIES_SMPTE432: NV_ENC_VUI_COLOR_PRIMARIES = 12;
pub const NV_ENC_VUI_COLOR_PRIMARIES_JEDEC_P22: NV_ENC_VUI_COLOR_PRIMARIES = 22;
pub type NV_ENC_VUI_COLOR_PRIMARIES = i32;
pub type _NV_ENC_VUI_COLOR_PRIMARIES = NV_ENC_VUI_COLOR_PRIMARIES;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_UNDEFINED: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 0;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_BT709: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 1;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_UNSPECIFIED: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 2;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_RESERVED: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 3;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_BT470M: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 4;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_BT470BG: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 5;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_SMPTE170M: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 6;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_SMPTE240M: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 7;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_LINEAR: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 8;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_LOG: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 9;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_LOG_SQRT: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 10;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_IEC61966_2_4: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 11;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_BT1361_ECG: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 12;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_SRGB: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 13;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_BT2020_10: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 14;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_BT2020_12: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 15;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_SMPTE2084: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 16;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_SMPTE428: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 17;
pub const NV_ENC_VUI_TRANSFER_CHARACTERISTIC_ARIB_STD_B67: NV_ENC_VUI_TRANSFER_CHARACTERISTIC = 18;
pub type NV_ENC_VUI_TRANSFER_CHARACTERISTIC = i32;
pub type _NV_ENC_VUI_TRANSFER_CHARACTERISTIC = NV_ENC_VUI_TRANSFER_CHARACTERISTIC;
pub const NV_ENC_VUI_MATRIX_COEFFS_RGB: NV_ENC_VUI_MATRIX_COEFFS = 0;
pub const NV_ENC_VUI_MATRIX_COEFFS_BT709: NV_ENC_VUI_MATRIX_COEFFS = 1;
pub const NV_ENC_VUI_MATRIX_COEFFS_UNSPECIFIED: NV_ENC_VUI_MATRIX_COEFFS = 2;
pub const NV_ENC_VUI_MATRIX_COEFFS_RESERVED: NV_ENC_VUI_MATRIX_COEFFS = 3;
pub const NV_ENC_VUI_MATRIX_COEFFS_FCC: NV_ENC_VUI_MATRIX_COEFFS = 4;
pub const NV_ENC_VUI_MATRIX_COEFFS_BT470BG: NV_ENC_VUI_MATRIX_COEFFS = 5;
pub const NV_ENC_VUI_MATRIX_COEFFS_SMPTE170M: NV_ENC_VUI_MATRIX_COEFFS = 6;
pub const NV_ENC_VUI_MATRIX_COEFFS_SMPTE240M: NV_ENC_VUI_MATRIX_COEFFS = 7;
pub const NV_ENC_VUI_MATRIX_COEFFS_YCGCO: NV_ENC_VUI_MATRIX_COEFFS = 8;
pub const NV_ENC_VUI_MATRIX_COEFFS_BT2020_NCL: NV_ENC_VUI_MATRIX_COEFFS = 9;
pub const NV_ENC_VUI_MATRIX_COEFFS_BT2020_CL: NV_ENC_VUI_MATRIX_COEFFS = 10;
pub const NV_ENC_VUI_MATRIX_COEFFS_SMPTE2085: NV_ENC_VUI_MATRIX_COEFFS = 11;
pub type NV_ENC_VUI_MATRIX_COEFFS = i32;
pub type _NV_ENC_VUI_MATRIX_COEFFS = NV_ENC_VUI_MATRIX_COEFFS;
pub const NV_ENC_LOOKAHEAD_LEVEL_0: NV_ENC_LOOKAHEAD_LEVEL = 0;
pub const NV_ENC_LOOKAHEAD_LEVEL_1: NV_ENC_LOOKAHEAD_LEVEL = 1;
pub const NV_ENC_LOOKAHEAD_LEVEL_2: NV_ENC_LOOKAHEAD_LEVEL = 2;
pub const NV_ENC_LOOKAHEAD_LEVEL_3: NV_ENC_LOOKAHEAD_LEVEL = 3;
pub const NV_ENC_LOOKAHEAD_LEVEL_AUTOSELECT: NV_ENC_LOOKAHEAD_LEVEL = 15;
pub type NV_ENC_LOOKAHEAD_LEVEL = i32;
pub type _NV_ENC_LOOKAHEAD_LEVEL = NV_ENC_LOOKAHEAD_LEVEL;
pub const NV_ENC_BIT_DEPTH_INVALID: NV_ENC_BIT_DEPTH = 0;
pub const NV_ENC_BIT_DEPTH_8: NV_ENC_BIT_DEPTH = 8;
pub const NV_ENC_BIT_DEPTH_10: NV_ENC_BIT_DEPTH = 10;
pub type NV_ENC_BIT_DEPTH = i32;
pub type _NV_ENC_BIT_DEPTH = NV_ENC_BIT_DEPTH;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_CAPS_PARAM {
    pub version: u32,
    pub capsToQuery: NV_ENC_CAPS,
    pub reserved: [u32; 62],
}
pub type _NV_ENC_CAPS_PARAM = NV_ENC_CAPS_PARAM;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_RESTORE_ENCODER_STATE_PARAMS {
    pub version: u32,
    pub bufferIdx: u32,
    pub state: NV_ENC_STATE_RESTORE_TYPE,
    pub reserved: u32,
    pub outputBitstream: NV_ENC_OUTPUT_PTR,
    pub completionEvent: *mut ::core::ffi::c_void,
    pub reserved1: [u32; 64],
    pub reserved2: [*mut ::core::ffi::c_void; 64],
}
pub type _NV_ENC_RESTORE_ENCODER_STATE_PARAMS = NV_ENC_RESTORE_ENCODER_STATE_PARAMS;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_OUTPUT_STATS_BLOCK {
    pub version: u32,
    pub QP: u8,
    pub reserved: [u8; 3],
    pub bitcount: u32,
    pub satdCost: u32,
    pub reserved1: [u32; 12],
}
pub type _NV_ENC_OUTPUT_STATS_BLOCK = NV_ENC_OUTPUT_STATS_BLOCK;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_OUTPUT_STATS_ROW {
    pub version: u32,
    pub QP: u8,
    pub reserved: [u8; 3],
    pub bitcount: u32,
    pub satdCost: u32,
    pub reserved1: [u32; 12],
}
pub type _NV_ENC_OUTPUT_STATS_ROW = NV_ENC_OUTPUT_STATS_ROW;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_ENCODE_OUT_PARAMS {
    pub version: u32,
    pub bitstreamSizeInBytes: u32,
    pub reserved: [u32; 62],
}
pub type _NV_ENC_ENCODE_OUT_PARAMS = NV_ENC_ENCODE_OUT_PARAMS;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_LOOKAHEAD_PIC_PARAMS {
    pub version: u32,
    pub reserved: u32,
    pub inputBuffer: NV_ENC_INPUT_PTR,
    pub pictureType: NV_ENC_PIC_TYPE,
    pub bufferFmt: NV_ENC_BUFFER_FORMAT,
    pub encodePicFlags: u32,
    pub reserved1: [u32; 61],
    pub reserved2: [*mut ::core::ffi::c_void; 64],
}
pub type _NV_ENC_LOOKAHEAD_PIC_PARAMS = NV_ENC_LOOKAHEAD_PIC_PARAMS;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_CREATE_INPUT_BUFFER {
    pub version: u32,
    pub width: u32,
    pub height: u32,
    pub memoryHeap: NV_ENC_MEMORY_HEAP,
    pub bufferFmt: NV_ENC_BUFFER_FORMAT,
    pub reserved: u32,
    pub inputBuffer: NV_ENC_INPUT_PTR,
    pub pSysMemBuffer: *mut ::core::ffi::c_void,
    pub reserved1: [u32; 58],
    pub reserved2: [*mut ::core::ffi::c_void; 63],
}
pub type _NV_ENC_CREATE_INPUT_BUFFER = NV_ENC_CREATE_INPUT_BUFFER;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_CREATE_BITSTREAM_BUFFER {
    pub version: u32,
    pub size: u32,
    pub memoryHeap: NV_ENC_MEMORY_HEAP,
    pub reserved: u32,
    pub bitstreamBuffer: NV_ENC_OUTPUT_PTR,
    pub bitstreamBufferPtr: *mut ::core::ffi::c_void,
    pub reserved1: [u32; 58],
    pub reserved2: [*mut ::core::ffi::c_void; 64],
}
pub type _NV_ENC_CREATE_BITSTREAM_BUFFER = NV_ENC_CREATE_BITSTREAM_BUFFER;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_MVECTOR {
    pub mvx: i16,
    pub mvy: i16,
}
pub type _NV_ENC_MVECTOR = NV_ENC_MVECTOR;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_H264_MV_DATA {
    pub mv: [NV_ENC_MVECTOR; 4],
    pub mbType: u8,
    pub partitionType: u8,
    pub reserved: u16,
    pub mbCost: u32,
}
pub type _NV_ENC_H264_MV_DATA = NV_ENC_H264_MV_DATA;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_HEVC_MV_DATA {
    pub mv: [NV_ENC_MVECTOR; 4],
    pub cuType: u8,
    pub cuSize: u8,
    pub partitionMode: u8,
    pub lastCUInCTB: u8,
}
pub type _NV_ENC_HEVC_MV_DATA = NV_ENC_HEVC_MV_DATA;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_CREATE_MV_BUFFER {
    pub version: u32,
    pub reserved: u32,
    pub mvBuffer: NV_ENC_OUTPUT_PTR,
    pub reserved1: [u32; 254],
    pub reserved2: [*mut ::core::ffi::c_void; 63],
}
pub type _NV_ENC_CREATE_MV_BUFFER = NV_ENC_CREATE_MV_BUFFER;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_QP {
    pub qpInterP: u32,
    pub qpInterB: u32,
    pub qpIntra: u32,
}
pub type _NV_ENC_QP = NV_ENC_QP;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_RC_PARAMS {
    pub version: u32,
    pub rateControlMode: NV_ENC_PARAMS_RC_MODE,
    pub constQP: NV_ENC_QP,
    pub averageBitRate: u32,
    pub maxBitRate: u32,
    pub vbvBufferSize: u32,
    pub vbvInitialDelay: u32,
    pub _bitfield_1: u32,
    pub minQP: NV_ENC_QP,
    pub maxQP: NV_ENC_QP,
    pub initialRCQP: NV_ENC_QP,
    pub temporallayerIdxMask: u32,
    pub temporalLayerQP: [u8; 8],
    pub targetQuality: u8,
    pub targetQualityLSB: u8,
    pub lookaheadDepth: u16,
    pub lowDelayKeyFrameScale: u8,
    pub yDcQPIndexOffset: i8,
    pub uDcQPIndexOffset: i8,
    pub vDcQPIndexOffset: i8,
    pub qpMapMode: NV_ENC_QP_MAP_MODE,
    pub multiPass: NV_ENC_MULTI_PASS,
    pub alphaLayerBitrateRatio: u32,
    pub cbQPIndexOffset: i8,
    pub crQPIndexOffset: i8,
    pub reserved2: u16,
    pub lookaheadLevel: NV_ENC_LOOKAHEAD_LEVEL,
    pub viewBitrateRatios: [u8; 7],
    pub reserved3: u8,
    pub reserved1: u32,
}
impl NV_ENC_RC_PARAMS {
    #[inline] pub fn enableMinQP(&self) -> u32 { (self._bitfield_1 >> 0) & 0x1 }
    #[inline] pub fn set_enableMinQP(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 0)) | (((v as u32) & 0x1) << 0); }
    #[inline] pub fn enableMaxQP(&self) -> u32 { (self._bitfield_1 >> 1) & 0x1 }
    #[inline] pub fn set_enableMaxQP(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 1)) | (((v as u32) & 0x1) << 1); }
    #[inline] pub fn enableInitialRCQP(&self) -> u32 { (self._bitfield_1 >> 2) & 0x1 }
    #[inline] pub fn set_enableInitialRCQP(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 2)) | (((v as u32) & 0x1) << 2); }
    #[inline] pub fn enableAQ(&self) -> u32 { (self._bitfield_1 >> 3) & 0x1 }
    #[inline] pub fn set_enableAQ(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 3)) | (((v as u32) & 0x1) << 3); }
    #[inline] pub fn reservedBitField1(&self) -> u32 { (self._bitfield_1 >> 4) & 0x1 }
    #[inline] pub fn set_reservedBitField1(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 4)) | (((v as u32) & 0x1) << 4); }
    #[inline] pub fn enableLookahead(&self) -> u32 { (self._bitfield_1 >> 5) & 0x1 }
    #[inline] pub fn set_enableLookahead(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 5)) | (((v as u32) & 0x1) << 5); }
    #[inline] pub fn disableIadapt(&self) -> u32 { (self._bitfield_1 >> 6) & 0x1 }
    #[inline] pub fn set_disableIadapt(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 6)) | (((v as u32) & 0x1) << 6); }
    #[inline] pub fn disableBadapt(&self) -> u32 { (self._bitfield_1 >> 7) & 0x1 }
    #[inline] pub fn set_disableBadapt(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 7)) | (((v as u32) & 0x1) << 7); }
    #[inline] pub fn enableTemporalAQ(&self) -> u32 { (self._bitfield_1 >> 8) & 0x1 }
    #[inline] pub fn set_enableTemporalAQ(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 8)) | (((v as u32) & 0x1) << 8); }
    #[inline] pub fn zeroReorderDelay(&self) -> u32 { (self._bitfield_1 >> 9) & 0x1 }
    #[inline] pub fn set_zeroReorderDelay(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 9)) | (((v as u32) & 0x1) << 9); }
    #[inline] pub fn enableNonRefP(&self) -> u32 { (self._bitfield_1 >> 10) & 0x1 }
    #[inline] pub fn set_enableNonRefP(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 10)) | (((v as u32) & 0x1) << 10); }
    #[inline] pub fn strictGOPTarget(&self) -> u32 { (self._bitfield_1 >> 11) & 0x1 }
    #[inline] pub fn set_strictGOPTarget(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 11)) | (((v as u32) & 0x1) << 11); }
    #[inline] pub fn aqStrength(&self) -> u32 { (self._bitfield_1 >> 12) & 0xF }
    #[inline] pub fn set_aqStrength(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0xF << 12)) | (((v as u32) & 0xF) << 12); }
    #[inline] pub fn enableExtLookahead(&self) -> u32 { (self._bitfield_1 >> 16) & 0x1 }
    #[inline] pub fn set_enableExtLookahead(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 16)) | (((v as u32) & 0x1) << 16); }
    #[inline] pub fn reservedBitFields(&self) -> u32 { (self._bitfield_1 >> 17) & 0x7FFF }
    #[inline] pub fn set_reservedBitFields(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x7FFF << 17)) | (((v as u32) & 0x7FFF) << 17); }
}
pub type _NV_ENC_RC_PARAMS = NV_ENC_RC_PARAMS;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_CLOCK_TIMESTAMP_SET {
    pub _bitfield_1: u32,
    pub timeOffset: u32,
}
impl NV_ENC_CLOCK_TIMESTAMP_SET {
    #[inline] pub fn countingTypeLSB(&self) -> u32 { (self._bitfield_1 >> 0) & 0x1 }
    #[inline] pub fn set_countingTypeLSB(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 0)) | (((v as u32) & 0x1) << 0); }
    #[inline] pub fn discontinuityFlag(&self) -> u32 { (self._bitfield_1 >> 1) & 0x1 }
    #[inline] pub fn set_discontinuityFlag(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 1)) | (((v as u32) & 0x1) << 1); }
    #[inline] pub fn cntDroppedFrames(&self) -> u32 { (self._bitfield_1 >> 2) & 0x1 }
    #[inline] pub fn set_cntDroppedFrames(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 2)) | (((v as u32) & 0x1) << 2); }
    #[inline] pub fn nFrames(&self) -> u32 { (self._bitfield_1 >> 3) & 0xFF }
    #[inline] pub fn set_nFrames(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0xFF << 3)) | (((v as u32) & 0xFF) << 3); }
    #[inline] pub fn secondsValue(&self) -> u32 { (self._bitfield_1 >> 11) & 0x3F }
    #[inline] pub fn set_secondsValue(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x3F << 11)) | (((v as u32) & 0x3F) << 11); }
    #[inline] pub fn minutesValue(&self) -> u32 { (self._bitfield_1 >> 17) & 0x3F }
    #[inline] pub fn set_minutesValue(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x3F << 17)) | (((v as u32) & 0x3F) << 17); }
    #[inline] pub fn hoursValue(&self) -> u32 { (self._bitfield_1 >> 23) & 0x1F }
    #[inline] pub fn set_hoursValue(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1F << 23)) | (((v as u32) & 0x1F) << 23); }
    #[inline] pub fn countingTypeMSB(&self) -> u32 { (self._bitfield_1 >> 28) & 0xF }
    #[inline] pub fn set_countingTypeMSB(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0xF << 28)) | (((v as u32) & 0xF) << 28); }
}
pub type _NV_ENC_CLOCK_TIMESTAMP_SET = NV_ENC_CLOCK_TIMESTAMP_SET;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_TIME_CODE {
    pub displayPicStruct: NV_ENC_DISPLAY_PIC_STRUCT,
    pub clockTimestamp: [NV_ENC_CLOCK_TIMESTAMP_SET; 3],
    pub skipClockTimestampInsertion: u32,
}
pub type _NV_ENC_TIME_CODE = NV_ENC_TIME_CODE;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct HEVC_3D_REFERENCE_DISPLAY_INFO {
    pub _bitfield_1: u32,
    pub precRefDisplayWidth: i32,
    pub precRefViewingDist: i32,
    pub numRefDisplaysMinus1: i32,
    pub leftViewId: [i32; 32],
    pub rightViewId: [i32; 32],
    pub exponentRefDisplayWidth: [i32; 32],
    pub mantissaRefDisplayWidth: [i32; 32],
    pub exponentRefViewingDistance: [i32; 32],
    pub mantissaRefViewingDistance: [i32; 32],
    pub numSampleShiftPlus512: [i32; 32],
    pub additionalShiftPresentFlag: [u8; 32],
    pub reserved2: [u32; 4],
}
impl HEVC_3D_REFERENCE_DISPLAY_INFO {
    #[inline] pub fn refViewingDistanceFlag(&self) -> u32 { (self._bitfield_1 >> 0) & 0x1 }
    #[inline] pub fn set_refViewingDistanceFlag(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 0)) | (((v as u32) & 0x1) << 0); }
    #[inline] pub fn threeDimensionalReferenceDisplaysExtensionFlag(&self) -> u32 { (self._bitfield_1 >> 1) & 0x1 }
    #[inline] pub fn set_threeDimensionalReferenceDisplaysExtensionFlag(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 1)) | (((v as u32) & 0x1) << 1); }
    #[inline] pub fn reserved(&self) -> u32 { (self._bitfield_1 >> 2) & 0x3FFFFFFF }
    #[inline] pub fn set_reserved(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x3FFFFFFF << 2)) | (((v as u32) & 0x3FFFFFFF) << 2); }
}
pub type _HEVC_3D_REFERENCE_DISPLAY_INFO = HEVC_3D_REFERENCE_DISPLAY_INFO;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct CHROMA_POINTS {
    pub x: u16,
    pub y: u16,
}
pub type _CHROMA_POINTS = CHROMA_POINTS;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct MASTERING_DISPLAY_INFO {
    pub g: CHROMA_POINTS,
    pub b: CHROMA_POINTS,
    pub r: CHROMA_POINTS,
    pub whitePoint: CHROMA_POINTS,
    pub maxLuma: u32,
    pub minLuma: u32,
}
pub type _MASTERING_DISPLAY_INFO = MASTERING_DISPLAY_INFO;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct CONTENT_LIGHT_LEVEL {
    pub maxContentLightLevel: u16,
    pub maxPicAverageLightLevel: u16,
}
pub type _CONTENT_LIGHT_LEVEL = CONTENT_LIGHT_LEVEL;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_CONFIG_H264_VUI_PARAMETERS {
    pub overscanInfoPresentFlag: u32,
    pub overscanInfo: u32,
    pub videoSignalTypePresentFlag: u32,
    pub videoFormat: NV_ENC_VUI_VIDEO_FORMAT,
    pub videoFullRangeFlag: u32,
    pub colourDescriptionPresentFlag: u32,
    pub colourPrimaries: NV_ENC_VUI_COLOR_PRIMARIES,
    pub transferCharacteristics: NV_ENC_VUI_TRANSFER_CHARACTERISTIC,
    pub colourMatrix: NV_ENC_VUI_MATRIX_COEFFS,
    pub chromaSampleLocationFlag: u32,
    pub chromaSampleLocationTop: u32,
    pub chromaSampleLocationBot: u32,
    pub bitstreamRestrictionFlag: u32,
    pub timingInfoPresentFlag: u32,
    pub numUnitInTicks: u32,
    pub timeScale: u32,
    pub reserved: [u32; 12],
}
pub type _NV_ENC_CONFIG_H264_VUI_PARAMETERS = NV_ENC_CONFIG_H264_VUI_PARAMETERS;
pub type NV_ENC_CONFIG_HEVC_VUI_PARAMETERS = NV_ENC_CONFIG_H264_VUI_PARAMETERS;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE {
    pub _bitfield_1: u32,
    pub reserved1: [u32; 3],
}
impl NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE {
    #[inline] pub fn numCandsPerBlk16x16(&self) -> u32 { (self._bitfield_1 >> 0) & 0xF }
    #[inline] pub fn set_numCandsPerBlk16x16(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0xF << 0)) | (((v as u32) & 0xF) << 0); }
    #[inline] pub fn numCandsPerBlk16x8(&self) -> u32 { (self._bitfield_1 >> 4) & 0xF }
    #[inline] pub fn set_numCandsPerBlk16x8(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0xF << 4)) | (((v as u32) & 0xF) << 4); }
    #[inline] pub fn numCandsPerBlk8x16(&self) -> u32 { (self._bitfield_1 >> 8) & 0xF }
    #[inline] pub fn set_numCandsPerBlk8x16(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0xF << 8)) | (((v as u32) & 0xF) << 8); }
    #[inline] pub fn numCandsPerBlk8x8(&self) -> u32 { (self._bitfield_1 >> 12) & 0xF }
    #[inline] pub fn set_numCandsPerBlk8x8(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0xF << 12)) | (((v as u32) & 0xF) << 12); }
    #[inline] pub fn numCandsPerSb(&self) -> u32 { (self._bitfield_1 >> 16) & 0xFF }
    #[inline] pub fn set_numCandsPerSb(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0xFF << 16)) | (((v as u32) & 0xFF) << 16); }
    #[inline] pub fn reserved(&self) -> u32 { (self._bitfield_1 >> 24) & 0xFF }
    #[inline] pub fn set_reserved(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0xFF << 24)) | (((v as u32) & 0xFF) << 24); }
}
pub type _NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE = NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NVENC_EXTERNAL_ME_HINT {
    pub _bitfield_1: u32,
}
impl NVENC_EXTERNAL_ME_HINT {
    #[inline] pub fn mvx(&self) -> i32 { ((self._bitfield_1 << 20) as i32) >> 20 }
    #[inline] pub fn set_mvx(&mut self, v: i32) { self._bitfield_1 = (self._bitfield_1 & !(0xFFF << 0)) | (((v as u32) & 0xFFF) << 0); }
    #[inline] pub fn mvy(&self) -> i32 { ((self._bitfield_1 << 10) as i32) >> 22 }
    #[inline] pub fn set_mvy(&mut self, v: i32) { self._bitfield_1 = (self._bitfield_1 & !(0x3FF << 12)) | (((v as u32) & 0x3FF) << 12); }
    #[inline] pub fn refidx(&self) -> i32 { ((self._bitfield_1 << 5) as i32) >> 27 }
    #[inline] pub fn set_refidx(&mut self, v: i32) { self._bitfield_1 = (self._bitfield_1 & !(0x1F << 22)) | (((v as u32) & 0x1F) << 22); }
    #[inline] pub fn dir(&self) -> i32 { ((self._bitfield_1 << 4) as i32) >> 31 }
    #[inline] pub fn set_dir(&mut self, v: i32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 27)) | (((v as u32) & 0x1) << 27); }
    #[inline] pub fn partType(&self) -> i32 { ((self._bitfield_1 << 2) as i32) >> 30 }
    #[inline] pub fn set_partType(&mut self, v: i32) { self._bitfield_1 = (self._bitfield_1 & !(0x3 << 28)) | (((v as u32) & 0x3) << 28); }
    #[inline] pub fn lastofPart(&self) -> i32 { ((self._bitfield_1 << 1) as i32) >> 31 }
    #[inline] pub fn set_lastofPart(&mut self, v: i32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 30)) | (((v as u32) & 0x1) << 30); }
    #[inline] pub fn lastOfMB(&self) -> i32 { ((self._bitfield_1 << 0) as i32) >> 31 }
    #[inline] pub fn set_lastOfMB(&mut self, v: i32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 31)) | (((v as u32) & 0x1) << 31); }
}
pub type _NVENC_EXTERNAL_ME_HINT = NVENC_EXTERNAL_ME_HINT;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NVENC_EXTERNAL_ME_SB_HINT {
    pub _bitfield_1: u16,
    pub _bitfield_2: u16,
    pub _bitfield_3: u16,
}
impl NVENC_EXTERNAL_ME_SB_HINT {
    #[inline] pub fn refidx(&self) -> i16 { ((self._bitfield_1 << 11) as i16) >> 11 }
    #[inline] pub fn set_refidx(&mut self, v: i16) { self._bitfield_1 = (self._bitfield_1 & !(0x1F << 0)) | (((v as u16) & 0x1F) << 0); }
    #[inline] pub fn direction(&self) -> i16 { ((self._bitfield_1 << 10) as i16) >> 15 }
    #[inline] pub fn set_direction(&mut self, v: i16) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 5)) | (((v as u16) & 0x1) << 5); }
    #[inline] pub fn bi(&self) -> i16 { ((self._bitfield_1 << 9) as i16) >> 15 }
    #[inline] pub fn set_bi(&mut self, v: i16) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 6)) | (((v as u16) & 0x1) << 6); }
    #[inline] pub fn partition_type(&self) -> i16 { ((self._bitfield_1 << 6) as i16) >> 13 }
    #[inline] pub fn set_partition_type(&mut self, v: i16) { self._bitfield_1 = (self._bitfield_1 & !(0x7 << 7)) | (((v as u16) & 0x7) << 7); }
    #[inline] pub fn x8(&self) -> i16 { ((self._bitfield_1 << 3) as i16) >> 13 }
    #[inline] pub fn set_x8(&mut self, v: i16) { self._bitfield_1 = (self._bitfield_1 & !(0x7 << 10)) | (((v as u16) & 0x7) << 10); }
    #[inline] pub fn last_of_cu(&self) -> i16 { ((self._bitfield_1 << 2) as i16) >> 15 }
    #[inline] pub fn set_last_of_cu(&mut self, v: i16) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 13)) | (((v as u16) & 0x1) << 13); }
    #[inline] pub fn last_of_sb(&self) -> i16 { ((self._bitfield_1 << 1) as i16) >> 15 }
    #[inline] pub fn set_last_of_sb(&mut self, v: i16) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 14)) | (((v as u16) & 0x1) << 14); }
    #[inline] pub fn reserved0(&self) -> i16 { ((self._bitfield_1 << 0) as i16) >> 15 }
    #[inline] pub fn set_reserved0(&mut self, v: i16) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 15)) | (((v as u16) & 0x1) << 15); }
    #[inline] pub fn mvx(&self) -> i16 { ((self._bitfield_2 << 2) as i16) >> 2 }
    #[inline] pub fn set_mvx(&mut self, v: i16) { self._bitfield_2 = (self._bitfield_2 & !(0x3FFF << 0)) | (((v as u16) & 0x3FFF) << 0); }
    #[inline] pub fn cu_size(&self) -> i16 { ((self._bitfield_2 << 0) as i16) >> 14 }
    #[inline] pub fn set_cu_size(&mut self, v: i16) { self._bitfield_2 = (self._bitfield_2 & !(0x3 << 14)) | (((v as u16) & 0x3) << 14); }
    #[inline] pub fn mvy(&self) -> i16 { ((self._bitfield_3 << 4) as i16) >> 4 }
    #[inline] pub fn set_mvy(&mut self, v: i16) { self._bitfield_3 = (self._bitfield_3 & !(0xFFF << 0)) | (((v as u16) & 0xFFF) << 0); }
    #[inline] pub fn y8(&self) -> i16 { ((self._bitfield_3 << 1) as i16) >> 13 }
    #[inline] pub fn set_y8(&mut self, v: i16) { self._bitfield_3 = (self._bitfield_3 & !(0x7 << 12)) | (((v as u16) & 0x7) << 12); }
    #[inline] pub fn reserved1(&self) -> i16 { ((self._bitfield_3 << 0) as i16) >> 15 }
    #[inline] pub fn set_reserved1(&mut self, v: i16) { self._bitfield_3 = (self._bitfield_3 & !(0x1 << 15)) | (((v as u16) & 0x1) << 15); }
}
pub type _NVENC_EXTERNAL_ME_SB_HINT = NVENC_EXTERNAL_ME_SB_HINT;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_CONFIG_H264 {
    pub _bitfield_1: u32,
    pub level: u32,
    pub idrPeriod: u32,
    pub separateColourPlaneFlag: u32,
    pub disableDeblockingFilterIDC: u32,
    pub numTemporalLayers: u32,
    pub spsId: u32,
    pub ppsId: u32,
    pub adaptiveTransformMode: NV_ENC_H264_ADAPTIVE_TRANSFORM_MODE,
    pub fmoMode: NV_ENC_H264_FMO_MODE,
    pub bdirectMode: NV_ENC_H264_BDIRECT_MODE,
    pub entropyCodingMode: NV_ENC_H264_ENTROPY_CODING_MODE,
    pub stereoMode: NV_ENC_STEREO_PACKING_MODE,
    pub intraRefreshPeriod: u32,
    pub intraRefreshCnt: u32,
    pub maxNumRefFrames: u32,
    pub sliceMode: u32,
    pub sliceModeData: u32,
    pub h264VUIParameters: NV_ENC_CONFIG_H264_VUI_PARAMETERS,
    pub ltrNumFrames: u32,
    pub ltrTrustMode: u32,
    pub chromaFormatIDC: u32,
    pub maxTemporalLayers: u32,
    pub useBFramesAsRef: NV_ENC_BFRAME_REF_MODE,
    pub numRefL0: NV_ENC_NUM_REF_FRAMES,
    pub numRefL1: NV_ENC_NUM_REF_FRAMES,
    pub outputBitDepth: NV_ENC_BIT_DEPTH,
    pub inputBitDepth: NV_ENC_BIT_DEPTH,
    pub tfLevel: NV_ENC_TEMPORAL_FILTER_LEVEL,
    pub reserved1: [u32; 264],
    pub reserved2: [*mut ::core::ffi::c_void; 64],
}
impl NV_ENC_CONFIG_H264 {
    #[inline] pub fn enableTemporalSVC(&self) -> u32 { (self._bitfield_1 >> 0) & 0x1 }
    #[inline] pub fn set_enableTemporalSVC(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 0)) | (((v as u32) & 0x1) << 0); }
    #[inline] pub fn enableStereoMVC(&self) -> u32 { (self._bitfield_1 >> 1) & 0x1 }
    #[inline] pub fn set_enableStereoMVC(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 1)) | (((v as u32) & 0x1) << 1); }
    #[inline] pub fn hierarchicalPFrames(&self) -> u32 { (self._bitfield_1 >> 2) & 0x1 }
    #[inline] pub fn set_hierarchicalPFrames(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 2)) | (((v as u32) & 0x1) << 2); }
    #[inline] pub fn hierarchicalBFrames(&self) -> u32 { (self._bitfield_1 >> 3) & 0x1 }
    #[inline] pub fn set_hierarchicalBFrames(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 3)) | (((v as u32) & 0x1) << 3); }
    #[inline] pub fn outputBufferingPeriodSEI(&self) -> u32 { (self._bitfield_1 >> 4) & 0x1 }
    #[inline] pub fn set_outputBufferingPeriodSEI(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 4)) | (((v as u32) & 0x1) << 4); }
    #[inline] pub fn outputPictureTimingSEI(&self) -> u32 { (self._bitfield_1 >> 5) & 0x1 }
    #[inline] pub fn set_outputPictureTimingSEI(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 5)) | (((v as u32) & 0x1) << 5); }
    #[inline] pub fn outputAUD(&self) -> u32 { (self._bitfield_1 >> 6) & 0x1 }
    #[inline] pub fn set_outputAUD(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 6)) | (((v as u32) & 0x1) << 6); }
    #[inline] pub fn disableSPSPPS(&self) -> u32 { (self._bitfield_1 >> 7) & 0x1 }
    #[inline] pub fn set_disableSPSPPS(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 7)) | (((v as u32) & 0x1) << 7); }
    #[inline] pub fn outputFramePackingSEI(&self) -> u32 { (self._bitfield_1 >> 8) & 0x1 }
    #[inline] pub fn set_outputFramePackingSEI(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 8)) | (((v as u32) & 0x1) << 8); }
    #[inline] pub fn outputRecoveryPointSEI(&self) -> u32 { (self._bitfield_1 >> 9) & 0x1 }
    #[inline] pub fn set_outputRecoveryPointSEI(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 9)) | (((v as u32) & 0x1) << 9); }
    #[inline] pub fn enableIntraRefresh(&self) -> u32 { (self._bitfield_1 >> 10) & 0x1 }
    #[inline] pub fn set_enableIntraRefresh(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 10)) | (((v as u32) & 0x1) << 10); }
    #[inline] pub fn enableConstrainedEncoding(&self) -> u32 { (self._bitfield_1 >> 11) & 0x1 }
    #[inline] pub fn set_enableConstrainedEncoding(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 11)) | (((v as u32) & 0x1) << 11); }
    #[inline] pub fn repeatSPSPPS(&self) -> u32 { (self._bitfield_1 >> 12) & 0x1 }
    #[inline] pub fn set_repeatSPSPPS(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 12)) | (((v as u32) & 0x1) << 12); }
    #[inline] pub fn enableVFR(&self) -> u32 { (self._bitfield_1 >> 13) & 0x1 }
    #[inline] pub fn set_enableVFR(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 13)) | (((v as u32) & 0x1) << 13); }
    #[inline] pub fn enableLTR(&self) -> u32 { (self._bitfield_1 >> 14) & 0x1 }
    #[inline] pub fn set_enableLTR(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 14)) | (((v as u32) & 0x1) << 14); }
    #[inline] pub fn qpPrimeYZeroTransformBypassFlag(&self) -> u32 { (self._bitfield_1 >> 15) & 0x1 }
    #[inline] pub fn set_qpPrimeYZeroTransformBypassFlag(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 15)) | (((v as u32) & 0x1) << 15); }
    #[inline] pub fn useConstrainedIntraPred(&self) -> u32 { (self._bitfield_1 >> 16) & 0x1 }
    #[inline] pub fn set_useConstrainedIntraPred(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 16)) | (((v as u32) & 0x1) << 16); }
    #[inline] pub fn enableFillerDataInsertion(&self) -> u32 { (self._bitfield_1 >> 17) & 0x1 }
    #[inline] pub fn set_enableFillerDataInsertion(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 17)) | (((v as u32) & 0x1) << 17); }
    #[inline] pub fn disableSVCPrefixNalu(&self) -> u32 { (self._bitfield_1 >> 18) & 0x1 }
    #[inline] pub fn set_disableSVCPrefixNalu(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 18)) | (((v as u32) & 0x1) << 18); }
    #[inline] pub fn enableScalabilityInfoSEI(&self) -> u32 { (self._bitfield_1 >> 19) & 0x1 }
    #[inline] pub fn set_enableScalabilityInfoSEI(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 19)) | (((v as u32) & 0x1) << 19); }
    #[inline] pub fn singleSliceIntraRefresh(&self) -> u32 { (self._bitfield_1 >> 20) & 0x1 }
    #[inline] pub fn set_singleSliceIntraRefresh(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 20)) | (((v as u32) & 0x1) << 20); }
    #[inline] pub fn enableTimeCode(&self) -> u32 { (self._bitfield_1 >> 21) & 0x1 }
    #[inline] pub fn set_enableTimeCode(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 21)) | (((v as u32) & 0x1) << 21); }
    #[inline] pub fn reservedBitFields(&self) -> u32 { (self._bitfield_1 >> 22) & 0x3FF }
    #[inline] pub fn set_reservedBitFields(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x3FF << 22)) | (((v as u32) & 0x3FF) << 22); }
}
pub type _NV_ENC_CONFIG_H264 = NV_ENC_CONFIG_H264;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_CONFIG_HEVC {
    pub level: u32,
    pub tier: u32,
    pub minCUSize: NV_ENC_HEVC_CUSIZE,
    pub maxCUSize: NV_ENC_HEVC_CUSIZE,
    pub _bitfield_1: u32,
    pub idrPeriod: u32,
    pub intraRefreshPeriod: u32,
    pub intraRefreshCnt: u32,
    pub maxNumRefFramesInDPB: u32,
    pub ltrNumFrames: u32,
    pub vpsId: u32,
    pub spsId: u32,
    pub ppsId: u32,
    pub sliceMode: u32,
    pub sliceModeData: u32,
    pub maxTemporalLayersMinus1: u32,
    pub hevcVUIParameters: NV_ENC_CONFIG_HEVC_VUI_PARAMETERS,
    pub ltrTrustMode: u32,
    pub useBFramesAsRef: NV_ENC_BFRAME_REF_MODE,
    pub numRefL0: NV_ENC_NUM_REF_FRAMES,
    pub numRefL1: NV_ENC_NUM_REF_FRAMES,
    pub tfLevel: NV_ENC_TEMPORAL_FILTER_LEVEL,
    pub disableDeblockingFilterIDC: u32,
    pub outputBitDepth: NV_ENC_BIT_DEPTH,
    pub inputBitDepth: NV_ENC_BIT_DEPTH,
    pub numTemporalLayers: u32,
    pub numViews: u32,
    pub reserved1: [u32; 208],
    pub reserved2: [*mut ::core::ffi::c_void; 64],
}
impl NV_ENC_CONFIG_HEVC {
    #[inline] pub fn useConstrainedIntraPred(&self) -> u32 { (self._bitfield_1 >> 0) & 0x1 }
    #[inline] pub fn set_useConstrainedIntraPred(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 0)) | (((v as u32) & 0x1) << 0); }
    #[inline] pub fn disableDeblockAcrossSliceBoundary(&self) -> u32 { (self._bitfield_1 >> 1) & 0x1 }
    #[inline] pub fn set_disableDeblockAcrossSliceBoundary(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 1)) | (((v as u32) & 0x1) << 1); }
    #[inline] pub fn outputBufferingPeriodSEI(&self) -> u32 { (self._bitfield_1 >> 2) & 0x1 }
    #[inline] pub fn set_outputBufferingPeriodSEI(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 2)) | (((v as u32) & 0x1) << 2); }
    #[inline] pub fn outputPictureTimingSEI(&self) -> u32 { (self._bitfield_1 >> 3) & 0x1 }
    #[inline] pub fn set_outputPictureTimingSEI(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 3)) | (((v as u32) & 0x1) << 3); }
    #[inline] pub fn outputAUD(&self) -> u32 { (self._bitfield_1 >> 4) & 0x1 }
    #[inline] pub fn set_outputAUD(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 4)) | (((v as u32) & 0x1) << 4); }
    #[inline] pub fn enableLTR(&self) -> u32 { (self._bitfield_1 >> 5) & 0x1 }
    #[inline] pub fn set_enableLTR(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 5)) | (((v as u32) & 0x1) << 5); }
    #[inline] pub fn disableSPSPPS(&self) -> u32 { (self._bitfield_1 >> 6) & 0x1 }
    #[inline] pub fn set_disableSPSPPS(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 6)) | (((v as u32) & 0x1) << 6); }
    #[inline] pub fn repeatSPSPPS(&self) -> u32 { (self._bitfield_1 >> 7) & 0x1 }
    #[inline] pub fn set_repeatSPSPPS(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 7)) | (((v as u32) & 0x1) << 7); }
    #[inline] pub fn enableIntraRefresh(&self) -> u32 { (self._bitfield_1 >> 8) & 0x1 }
    #[inline] pub fn set_enableIntraRefresh(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 8)) | (((v as u32) & 0x1) << 8); }
    #[inline] pub fn chromaFormatIDC(&self) -> u32 { (self._bitfield_1 >> 9) & 0x3 }
    #[inline] pub fn set_chromaFormatIDC(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x3 << 9)) | (((v as u32) & 0x3) << 9); }
    #[inline] pub fn reserved3(&self) -> u32 { (self._bitfield_1 >> 11) & 0x7 }
    #[inline] pub fn set_reserved3(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x7 << 11)) | (((v as u32) & 0x7) << 11); }
    #[inline] pub fn enableFillerDataInsertion(&self) -> u32 { (self._bitfield_1 >> 14) & 0x1 }
    #[inline] pub fn set_enableFillerDataInsertion(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 14)) | (((v as u32) & 0x1) << 14); }
    #[inline] pub fn enableConstrainedEncoding(&self) -> u32 { (self._bitfield_1 >> 15) & 0x1 }
    #[inline] pub fn set_enableConstrainedEncoding(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 15)) | (((v as u32) & 0x1) << 15); }
    #[inline] pub fn enableAlphaLayerEncoding(&self) -> u32 { (self._bitfield_1 >> 16) & 0x1 }
    #[inline] pub fn set_enableAlphaLayerEncoding(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 16)) | (((v as u32) & 0x1) << 16); }
    #[inline] pub fn singleSliceIntraRefresh(&self) -> u32 { (self._bitfield_1 >> 17) & 0x1 }
    #[inline] pub fn set_singleSliceIntraRefresh(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 17)) | (((v as u32) & 0x1) << 17); }
    #[inline] pub fn outputRecoveryPointSEI(&self) -> u32 { (self._bitfield_1 >> 18) & 0x1 }
    #[inline] pub fn set_outputRecoveryPointSEI(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 18)) | (((v as u32) & 0x1) << 18); }
    #[inline] pub fn outputTimeCodeSEI(&self) -> u32 { (self._bitfield_1 >> 19) & 0x1 }
    #[inline] pub fn set_outputTimeCodeSEI(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 19)) | (((v as u32) & 0x1) << 19); }
    #[inline] pub fn enableTemporalSVC(&self) -> u32 { (self._bitfield_1 >> 20) & 0x1 }
    #[inline] pub fn set_enableTemporalSVC(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 20)) | (((v as u32) & 0x1) << 20); }
    #[inline] pub fn enableMVHEVC(&self) -> u32 { (self._bitfield_1 >> 21) & 0x1 }
    #[inline] pub fn set_enableMVHEVC(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 21)) | (((v as u32) & 0x1) << 21); }
    #[inline] pub fn outputHevc3DReferenceDisplayInfo(&self) -> u32 { (self._bitfield_1 >> 22) & 0x1 }
    #[inline] pub fn set_outputHevc3DReferenceDisplayInfo(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 22)) | (((v as u32) & 0x1) << 22); }
    #[inline] pub fn outputMaxCll(&self) -> u32 { (self._bitfield_1 >> 23) & 0x1 }
    #[inline] pub fn set_outputMaxCll(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 23)) | (((v as u32) & 0x1) << 23); }
    #[inline] pub fn outputMasteringDisplay(&self) -> u32 { (self._bitfield_1 >> 24) & 0x1 }
    #[inline] pub fn set_outputMasteringDisplay(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 24)) | (((v as u32) & 0x1) << 24); }
    #[inline] pub fn reserved0(&self) -> u32 { (self._bitfield_1 >> 25) & 0x1 }
    #[inline] pub fn set_reserved0(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 25)) | (((v as u32) & 0x1) << 25); }
    #[inline] pub fn enableRefPicListModification(&self) -> u32 { (self._bitfield_1 >> 26) & 0x1 }
    #[inline] pub fn set_enableRefPicListModification(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 26)) | (((v as u32) & 0x1) << 26); }
    #[inline] pub fn reserved(&self) -> u32 { (self._bitfield_1 >> 27) & 0x1F }
    #[inline] pub fn set_reserved(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1F << 27)) | (((v as u32) & 0x1F) << 27); }
}
pub type _NV_ENC_CONFIG_HEVC = NV_ENC_CONFIG_HEVC;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_FILM_GRAIN_PARAMS_AV1 {
    pub _bitfield_1: u32,
    pub pointYValue: [u8; 14],
    pub pointYScaling: [u8; 14],
    pub pointCbValue: [u8; 10],
    pub pointCbScaling: [u8; 10],
    pub pointCrValue: [u8; 10],
    pub pointCrScaling: [u8; 10],
    pub arCoeffsYPlus128: [u8; 24],
    pub arCoeffsCbPlus128: [u8; 25],
    pub arCoeffsCrPlus128: [u8; 25],
    pub reserved2: [u8; 2],
    pub cbMult: u8,
    pub cbLumaMult: u8,
    pub cbOffset: u16,
    pub crMult: u8,
    pub crLumaMult: u8,
    pub crOffset: u16,
}
impl NV_ENC_FILM_GRAIN_PARAMS_AV1 {
    #[inline] pub fn applyGrain(&self) -> u32 { (self._bitfield_1 >> 0) & 0x1 }
    #[inline] pub fn set_applyGrain(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 0)) | (((v as u32) & 0x1) << 0); }
    #[inline] pub fn chromaScalingFromLuma(&self) -> u32 { (self._bitfield_1 >> 1) & 0x1 }
    #[inline] pub fn set_chromaScalingFromLuma(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 1)) | (((v as u32) & 0x1) << 1); }
    #[inline] pub fn overlapFlag(&self) -> u32 { (self._bitfield_1 >> 2) & 0x1 }
    #[inline] pub fn set_overlapFlag(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 2)) | (((v as u32) & 0x1) << 2); }
    #[inline] pub fn clipToRestrictedRange(&self) -> u32 { (self._bitfield_1 >> 3) & 0x1 }
    #[inline] pub fn set_clipToRestrictedRange(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 3)) | (((v as u32) & 0x1) << 3); }
    #[inline] pub fn grainScalingMinus8(&self) -> u32 { (self._bitfield_1 >> 4) & 0x3 }
    #[inline] pub fn set_grainScalingMinus8(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x3 << 4)) | (((v as u32) & 0x3) << 4); }
    #[inline] pub fn arCoeffLag(&self) -> u32 { (self._bitfield_1 >> 6) & 0x3 }
    #[inline] pub fn set_arCoeffLag(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x3 << 6)) | (((v as u32) & 0x3) << 6); }
    #[inline] pub fn numYPoints(&self) -> u32 { (self._bitfield_1 >> 8) & 0xF }
    #[inline] pub fn set_numYPoints(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0xF << 8)) | (((v as u32) & 0xF) << 8); }
    #[inline] pub fn numCbPoints(&self) -> u32 { (self._bitfield_1 >> 12) & 0xF }
    #[inline] pub fn set_numCbPoints(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0xF << 12)) | (((v as u32) & 0xF) << 12); }
    #[inline] pub fn numCrPoints(&self) -> u32 { (self._bitfield_1 >> 16) & 0xF }
    #[inline] pub fn set_numCrPoints(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0xF << 16)) | (((v as u32) & 0xF) << 16); }
    #[inline] pub fn arCoeffShiftMinus6(&self) -> u32 { (self._bitfield_1 >> 20) & 0x3 }
    #[inline] pub fn set_arCoeffShiftMinus6(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x3 << 20)) | (((v as u32) & 0x3) << 20); }
    #[inline] pub fn grainScaleShift(&self) -> u32 { (self._bitfield_1 >> 22) & 0x3 }
    #[inline] pub fn set_grainScaleShift(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x3 << 22)) | (((v as u32) & 0x3) << 22); }
    #[inline] pub fn reserved1(&self) -> u32 { (self._bitfield_1 >> 24) & 0xFF }
    #[inline] pub fn set_reserved1(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0xFF << 24)) | (((v as u32) & 0xFF) << 24); }
}
pub type _NV_ENC_FILM_GRAIN_PARAMS_AV1 = NV_ENC_FILM_GRAIN_PARAMS_AV1;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_CONFIG_AV1 {
    pub level: u32,
    pub tier: u32,
    pub minPartSize: NV_ENC_AV1_PART_SIZE,
    pub maxPartSize: NV_ENC_AV1_PART_SIZE,
    pub _bitfield_1: u32,
    pub idrPeriod: u32,
    pub intraRefreshPeriod: u32,
    pub intraRefreshCnt: u32,
    pub maxNumRefFramesInDPB: u32,
    pub numTileColumns: u32,
    pub numTileRows: u32,
    pub reserved2: u32,
    pub tileWidths: *mut u32,
    pub tileHeights: *mut u32,
    pub maxTemporalLayersMinus1: u32,
    pub colorPrimaries: NV_ENC_VUI_COLOR_PRIMARIES,
    pub transferCharacteristics: NV_ENC_VUI_TRANSFER_CHARACTERISTIC,
    pub matrixCoefficients: NV_ENC_VUI_MATRIX_COEFFS,
    pub colorRange: u32,
    pub chromaSamplePosition: u32,
    pub useBFramesAsRef: NV_ENC_BFRAME_REF_MODE,
    pub filmGrainParams: *mut NV_ENC_FILM_GRAIN_PARAMS_AV1,
    pub numFwdRefs: NV_ENC_NUM_REF_FRAMES,
    pub numBwdRefs: NV_ENC_NUM_REF_FRAMES,
    pub outputBitDepth: NV_ENC_BIT_DEPTH,
    pub inputBitDepth: NV_ENC_BIT_DEPTH,
    pub ltrNumFrames: u32,
    pub numTemporalLayers: u32,
    pub tfLevel: NV_ENC_TEMPORAL_FILTER_LEVEL,
    pub reserved1: [u32; 230],
    pub reserved3: [*mut ::core::ffi::c_void; 62],
}
impl NV_ENC_CONFIG_AV1 {
    #[inline] pub fn outputAnnexBFormat(&self) -> u32 { (self._bitfield_1 >> 0) & 0x1 }
    #[inline] pub fn set_outputAnnexBFormat(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 0)) | (((v as u32) & 0x1) << 0); }
    #[inline] pub fn enableTimingInfo(&self) -> u32 { (self._bitfield_1 >> 1) & 0x1 }
    #[inline] pub fn set_enableTimingInfo(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 1)) | (((v as u32) & 0x1) << 1); }
    #[inline] pub fn enableDecoderModelInfo(&self) -> u32 { (self._bitfield_1 >> 2) & 0x1 }
    #[inline] pub fn set_enableDecoderModelInfo(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 2)) | (((v as u32) & 0x1) << 2); }
    #[inline] pub fn enableFrameIdNumbers(&self) -> u32 { (self._bitfield_1 >> 3) & 0x1 }
    #[inline] pub fn set_enableFrameIdNumbers(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 3)) | (((v as u32) & 0x1) << 3); }
    #[inline] pub fn disableSeqHdr(&self) -> u32 { (self._bitfield_1 >> 4) & 0x1 }
    #[inline] pub fn set_disableSeqHdr(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 4)) | (((v as u32) & 0x1) << 4); }
    #[inline] pub fn repeatSeqHdr(&self) -> u32 { (self._bitfield_1 >> 5) & 0x1 }
    #[inline] pub fn set_repeatSeqHdr(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 5)) | (((v as u32) & 0x1) << 5); }
    #[inline] pub fn enableIntraRefresh(&self) -> u32 { (self._bitfield_1 >> 6) & 0x1 }
    #[inline] pub fn set_enableIntraRefresh(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 6)) | (((v as u32) & 0x1) << 6); }
    #[inline] pub fn chromaFormatIDC(&self) -> u32 { (self._bitfield_1 >> 7) & 0x3 }
    #[inline] pub fn set_chromaFormatIDC(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x3 << 7)) | (((v as u32) & 0x3) << 7); }
    #[inline] pub fn enableBitstreamPadding(&self) -> u32 { (self._bitfield_1 >> 9) & 0x1 }
    #[inline] pub fn set_enableBitstreamPadding(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 9)) | (((v as u32) & 0x1) << 9); }
    #[inline] pub fn enableCustomTileConfig(&self) -> u32 { (self._bitfield_1 >> 10) & 0x1 }
    #[inline] pub fn set_enableCustomTileConfig(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 10)) | (((v as u32) & 0x1) << 10); }
    #[inline] pub fn enableFilmGrainParams(&self) -> u32 { (self._bitfield_1 >> 11) & 0x1 }
    #[inline] pub fn set_enableFilmGrainParams(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 11)) | (((v as u32) & 0x1) << 11); }
    #[inline] pub fn enableLTR(&self) -> u32 { (self._bitfield_1 >> 12) & 0x1 }
    #[inline] pub fn set_enableLTR(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 12)) | (((v as u32) & 0x1) << 12); }
    #[inline] pub fn enableTemporalSVC(&self) -> u32 { (self._bitfield_1 >> 13) & 0x1 }
    #[inline] pub fn set_enableTemporalSVC(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 13)) | (((v as u32) & 0x1) << 13); }
    #[inline] pub fn outputMaxCll(&self) -> u32 { (self._bitfield_1 >> 14) & 0x1 }
    #[inline] pub fn set_outputMaxCll(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 14)) | (((v as u32) & 0x1) << 14); }
    #[inline] pub fn outputMasteringDisplay(&self) -> u32 { (self._bitfield_1 >> 15) & 0x1 }
    #[inline] pub fn set_outputMasteringDisplay(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 15)) | (((v as u32) & 0x1) << 15); }
    #[inline] pub fn reserved4(&self) -> u32 { (self._bitfield_1 >> 16) & 0x3 }
    #[inline] pub fn set_reserved4(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x3 << 16)) | (((v as u32) & 0x3) << 16); }
    #[inline] pub fn reserved(&self) -> u32 { (self._bitfield_1 >> 18) & 0x3FFF }
    #[inline] pub fn set_reserved(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x3FFF << 18)) | (((v as u32) & 0x3FFF) << 18); }
}
pub type _NV_ENC_CONFIG_AV1 = NV_ENC_CONFIG_AV1;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_CONFIG_H264_MEONLY {
    pub _bitfield_1: u32,
    pub reserved1: [u32; 255],
    pub reserved2: [*mut ::core::ffi::c_void; 64],
}
impl NV_ENC_CONFIG_H264_MEONLY {
    #[inline] pub fn disablePartition16x16(&self) -> u32 { (self._bitfield_1 >> 0) & 0x1 }
    #[inline] pub fn set_disablePartition16x16(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 0)) | (((v as u32) & 0x1) << 0); }
    #[inline] pub fn disablePartition8x16(&self) -> u32 { (self._bitfield_1 >> 1) & 0x1 }
    #[inline] pub fn set_disablePartition8x16(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 1)) | (((v as u32) & 0x1) << 1); }
    #[inline] pub fn disablePartition16x8(&self) -> u32 { (self._bitfield_1 >> 2) & 0x1 }
    #[inline] pub fn set_disablePartition16x8(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 2)) | (((v as u32) & 0x1) << 2); }
    #[inline] pub fn disablePartition8x8(&self) -> u32 { (self._bitfield_1 >> 3) & 0x1 }
    #[inline] pub fn set_disablePartition8x8(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 3)) | (((v as u32) & 0x1) << 3); }
    #[inline] pub fn disableIntraSearch(&self) -> u32 { (self._bitfield_1 >> 4) & 0x1 }
    #[inline] pub fn set_disableIntraSearch(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 4)) | (((v as u32) & 0x1) << 4); }
    #[inline] pub fn bStereoEnable(&self) -> u32 { (self._bitfield_1 >> 5) & 0x1 }
    #[inline] pub fn set_bStereoEnable(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 5)) | (((v as u32) & 0x1) << 5); }
    #[inline] pub fn reserved(&self) -> u32 { (self._bitfield_1 >> 6) & 0x3FFFFFF }
    #[inline] pub fn set_reserved(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x3FFFFFF << 6)) | (((v as u32) & 0x3FFFFFF) << 6); }
}
pub type _NV_ENC_CONFIG_H264_MEONLY = NV_ENC_CONFIG_H264_MEONLY;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_CONFIG_HEVC_MEONLY {
    pub reserved: [u32; 256],
    pub reserved1: [*mut ::core::ffi::c_void; 64],
}
pub type _NV_ENC_CONFIG_HEVC_MEONLY = NV_ENC_CONFIG_HEVC_MEONLY;
#[repr(C)]
#[derive(Copy, Clone)]
pub union NV_ENC_CODEC_CONFIG {
    pub h264Config: NV_ENC_CONFIG_H264,
    pub hevcConfig: NV_ENC_CONFIG_HEVC,
    pub av1Config: NV_ENC_CONFIG_AV1,
    pub h264MeOnlyConfig: NV_ENC_CONFIG_H264_MEONLY,
    pub hevcMeOnlyConfig: NV_ENC_CONFIG_HEVC_MEONLY,
    pub reserved: [u32; 320],
}
pub type _NV_ENC_CODEC_CONFIG = NV_ENC_CODEC_CONFIG;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_CONFIG {
    pub version: u32,
    pub profileGUID: GUID,
    pub gopLength: u32,
    pub frameIntervalP: i32,
    pub monoChromeEncoding: u32,
    pub frameFieldMode: NV_ENC_PARAMS_FRAME_FIELD_MODE,
    pub mvPrecision: NV_ENC_MV_PRECISION,
    pub rcParams: NV_ENC_RC_PARAMS,
    pub encodeCodecConfig: NV_ENC_CODEC_CONFIG,
    pub reserved: [u32; 278],
    pub reserved2: [*mut ::core::ffi::c_void; 64],
}
pub type _NV_ENC_CONFIG = NV_ENC_CONFIG;
pub const NV_ENC_TUNING_INFO_UNDEFINED: NV_ENC_TUNING_INFO = 0;
pub const NV_ENC_TUNING_INFO_HIGH_QUALITY: NV_ENC_TUNING_INFO = 1;
pub const NV_ENC_TUNING_INFO_LOW_LATENCY: NV_ENC_TUNING_INFO = 2;
pub const NV_ENC_TUNING_INFO_ULTRA_LOW_LATENCY: NV_ENC_TUNING_INFO = 3;
pub const NV_ENC_TUNING_INFO_LOSSLESS: NV_ENC_TUNING_INFO = 4;
pub const NV_ENC_TUNING_INFO_ULTRA_HIGH_QUALITY: NV_ENC_TUNING_INFO = 5;
pub const NV_ENC_TUNING_INFO_COUNT: NV_ENC_TUNING_INFO = 6;
pub type NV_ENC_TUNING_INFO = i32;
pub const NV_ENC_SPLIT_AUTO_MODE: NV_ENC_SPLIT_ENCODE_MODE = 0;
pub const NV_ENC_SPLIT_AUTO_FORCED_MODE: NV_ENC_SPLIT_ENCODE_MODE = 1;
pub const NV_ENC_SPLIT_TWO_FORCED_MODE: NV_ENC_SPLIT_ENCODE_MODE = 2;
pub const NV_ENC_SPLIT_THREE_FORCED_MODE: NV_ENC_SPLIT_ENCODE_MODE = 3;
pub const NV_ENC_SPLIT_FOUR_FORCED_MODE: NV_ENC_SPLIT_ENCODE_MODE = 4;
pub const NV_ENC_SPLIT_DISABLE_MODE: NV_ENC_SPLIT_ENCODE_MODE = 15;
pub type NV_ENC_SPLIT_ENCODE_MODE = i32;
pub type _NV_ENC_SPLIT_ENCODE_MODE = NV_ENC_SPLIT_ENCODE_MODE;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_INITIALIZE_PARAMS {
    pub version: u32,
    pub encodeGUID: GUID,
    pub presetGUID: GUID,
    pub encodeWidth: u32,
    pub encodeHeight: u32,
    pub darWidth: u32,
    pub darHeight: u32,
    pub frameRateNum: u32,
    pub frameRateDen: u32,
    pub enableEncodeAsync: u32,
    pub enablePTD: u32,
    pub _bitfield_1: u32,
    pub privDataSize: u32,
    pub reserved: u32,
    pub privData: *mut ::core::ffi::c_void,
    pub encodeConfig: *mut NV_ENC_CONFIG,
    pub maxEncodeWidth: u32,
    pub maxEncodeHeight: u32,
    pub maxMEHintCountsPerBlock: [NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE; 2],
    pub tuningInfo: NV_ENC_TUNING_INFO,
    pub bufferFormat: NV_ENC_BUFFER_FORMAT,
    pub numStateBuffers: u32,
    pub outputStatsLevel: NV_ENC_OUTPUT_STATS_LEVEL,
    pub reserved1: [u32; 284],
    pub reserved2: [*mut ::core::ffi::c_void; 64],
}
impl NV_ENC_INITIALIZE_PARAMS {
    #[inline] pub fn reportSliceOffsets(&self) -> u32 { (self._bitfield_1 >> 0) & 0x1 }
    #[inline] pub fn set_reportSliceOffsets(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 0)) | (((v as u32) & 0x1) << 0); }
    #[inline] pub fn enableSubFrameWrite(&self) -> u32 { (self._bitfield_1 >> 1) & 0x1 }
    #[inline] pub fn set_enableSubFrameWrite(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 1)) | (((v as u32) & 0x1) << 1); }
    #[inline] pub fn enableExternalMEHints(&self) -> u32 { (self._bitfield_1 >> 2) & 0x1 }
    #[inline] pub fn set_enableExternalMEHints(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 2)) | (((v as u32) & 0x1) << 2); }
    #[inline] pub fn enableMEOnlyMode(&self) -> u32 { (self._bitfield_1 >> 3) & 0x1 }
    #[inline] pub fn set_enableMEOnlyMode(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 3)) | (((v as u32) & 0x1) << 3); }
    #[inline] pub fn enableWeightedPrediction(&self) -> u32 { (self._bitfield_1 >> 4) & 0x1 }
    #[inline] pub fn set_enableWeightedPrediction(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 4)) | (((v as u32) & 0x1) << 4); }
    #[inline] pub fn splitEncodeMode(&self) -> u32 { (self._bitfield_1 >> 5) & 0xF }
    #[inline] pub fn set_splitEncodeMode(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0xF << 5)) | (((v as u32) & 0xF) << 5); }
    #[inline] pub fn enableOutputInVidmem(&self) -> u32 { (self._bitfield_1 >> 9) & 0x1 }
    #[inline] pub fn set_enableOutputInVidmem(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 9)) | (((v as u32) & 0x1) << 9); }
    #[inline] pub fn enableReconFrameOutput(&self) -> u32 { (self._bitfield_1 >> 10) & 0x1 }
    #[inline] pub fn set_enableReconFrameOutput(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 10)) | (((v as u32) & 0x1) << 10); }
    #[inline] pub fn enableOutputStats(&self) -> u32 { (self._bitfield_1 >> 11) & 0x1 }
    #[inline] pub fn set_enableOutputStats(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 11)) | (((v as u32) & 0x1) << 11); }
    #[inline] pub fn enableUniDirectionalB(&self) -> u32 { (self._bitfield_1 >> 12) & 0x1 }
    #[inline] pub fn set_enableUniDirectionalB(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 12)) | (((v as u32) & 0x1) << 12); }
    #[inline] pub fn reservedBitFields(&self) -> u32 { (self._bitfield_1 >> 13) & 0x7FFFF }
    #[inline] pub fn set_reservedBitFields(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x7FFFF << 13)) | (((v as u32) & 0x7FFFF) << 13); }
}
pub type _NV_ENC_INITIALIZE_PARAMS = NV_ENC_INITIALIZE_PARAMS;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_RECONFIGURE_PARAMS {
    pub version: u32,
    pub reserved: u32,
    pub reInitEncodeParams: NV_ENC_INITIALIZE_PARAMS,
    pub _bitfield_1: u32,
    pub reserved2: u32,
}
impl NV_ENC_RECONFIGURE_PARAMS {
    #[inline] pub fn resetEncoder(&self) -> u32 { (self._bitfield_1 >> 0) & 0x1 }
    #[inline] pub fn set_resetEncoder(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 0)) | (((v as u32) & 0x1) << 0); }
    #[inline] pub fn forceIDR(&self) -> u32 { (self._bitfield_1 >> 1) & 0x1 }
    #[inline] pub fn set_forceIDR(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 1)) | (((v as u32) & 0x1) << 1); }
    #[inline] pub fn reserved1(&self) -> u32 { (self._bitfield_1 >> 2) & 0x3FFFFFFF }
    #[inline] pub fn set_reserved1(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x3FFFFFFF << 2)) | (((v as u32) & 0x3FFFFFFF) << 2); }
}
pub type _NV_ENC_RECONFIGURE_PARAMS = NV_ENC_RECONFIGURE_PARAMS;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_PRESET_CONFIG {
    pub version: u32,
    pub reserved: u32,
    pub presetCfg: NV_ENC_CONFIG,
    pub reserved1: [u32; 256],
    pub reserved2: [*mut ::core::ffi::c_void; 64],
}
pub type _NV_ENC_PRESET_CONFIG = NV_ENC_PRESET_CONFIG;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_PIC_PARAMS_MVC {
    pub version: u32,
    pub viewID: u32,
    pub temporalID: u32,
    pub priorityID: u32,
    pub reserved1: [u32; 12],
    pub reserved2: [*mut ::core::ffi::c_void; 8],
}
pub type _NV_ENC_PIC_PARAMS_MVC = NV_ENC_PIC_PARAMS_MVC;
#[repr(C)]
#[derive(Copy, Clone)]
pub union NV_ENC_PIC_PARAMS_H264_EXT {
    pub mvcPicParams: NV_ENC_PIC_PARAMS_MVC,
    pub reserved1: [u32; 32],
}
pub type _NV_ENC_PIC_PARAMS_H264_EXT = NV_ENC_PIC_PARAMS_H264_EXT;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_SEI_PAYLOAD {
    pub payloadSize: u32,
    pub payloadType: u32,
    pub payload: *mut u8,
}
pub type _NV_ENC_SEI_PAYLOAD = NV_ENC_SEI_PAYLOAD;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_PIC_PARAMS_H264 {
    pub displayPOCSyntax: u32,
    pub reserved3: u32,
    pub refPicFlag: u32,
    pub colourPlaneId: u32,
    pub forceIntraRefreshWithFrameCnt: u32,
    pub _bitfield_1: u32,
    pub sliceTypeData: *mut u8,
    pub sliceTypeArrayCnt: u32,
    pub seiPayloadArrayCnt: u32,
    pub seiPayloadArray: *mut NV_ENC_SEI_PAYLOAD,
    pub sliceMode: u32,
    pub sliceModeData: u32,
    pub ltrMarkFrameIdx: u32,
    pub ltrUseFrameBitmap: u32,
    pub ltrUsageMode: u32,
    pub forceIntraSliceCount: u32,
    pub forceIntraSliceIdx: *mut u32,
    pub h264ExtPicParams: NV_ENC_PIC_PARAMS_H264_EXT,
    pub timeCode: NV_ENC_TIME_CODE,
    pub reserved: [u32; 202],
    pub reserved2: [*mut ::core::ffi::c_void; 61],
}
impl NV_ENC_PIC_PARAMS_H264 {
    #[inline] pub fn constrainedFrame(&self) -> u32 { (self._bitfield_1 >> 0) & 0x1 }
    #[inline] pub fn set_constrainedFrame(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 0)) | (((v as u32) & 0x1) << 0); }
    #[inline] pub fn sliceModeDataUpdate(&self) -> u32 { (self._bitfield_1 >> 1) & 0x1 }
    #[inline] pub fn set_sliceModeDataUpdate(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 1)) | (((v as u32) & 0x1) << 1); }
    #[inline] pub fn ltrMarkFrame(&self) -> u32 { (self._bitfield_1 >> 2) & 0x1 }
    #[inline] pub fn set_ltrMarkFrame(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 2)) | (((v as u32) & 0x1) << 2); }
    #[inline] pub fn ltrUseFrames(&self) -> u32 { (self._bitfield_1 >> 3) & 0x1 }
    #[inline] pub fn set_ltrUseFrames(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 3)) | (((v as u32) & 0x1) << 3); }
    #[inline] pub fn reservedBitFields(&self) -> u32 { (self._bitfield_1 >> 4) & 0xFFFFFFF }
    #[inline] pub fn set_reservedBitFields(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0xFFFFFFF << 4)) | (((v as u32) & 0xFFFFFFF) << 4); }
}
pub type _NV_ENC_PIC_PARAMS_H264 = NV_ENC_PIC_PARAMS_H264;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_PIC_PARAMS_HEVC {
    pub displayPOCSyntax: u32,
    pub refPicFlag: u32,
    pub temporalId: u32,
    pub forceIntraRefreshWithFrameCnt: u32,
    pub _bitfield_1: u32,
    pub reserved1: u32,
    pub sliceTypeData: *mut u8,
    pub sliceTypeArrayCnt: u32,
    pub sliceMode: u32,
    pub sliceModeData: u32,
    pub ltrMarkFrameIdx: u32,
    pub ltrUseFrameBitmap: u32,
    pub ltrUsageMode: u32,
    pub seiPayloadArrayCnt: u32,
    pub reserved: u32,
    pub seiPayloadArray: *mut NV_ENC_SEI_PAYLOAD,
    pub timeCode: NV_ENC_TIME_CODE,
    pub numTemporalLayers: u32,
    pub viewId: u32,
    pub p3DReferenceDisplayInfo: *mut HEVC_3D_REFERENCE_DISPLAY_INFO,
    pub pMaxCll: *mut CONTENT_LIGHT_LEVEL,
    pub pMasteringDisplay: *mut MASTERING_DISPLAY_INFO,
    pub reserved2: [u32; 234],
    pub reserved3: [*mut ::core::ffi::c_void; 58],
}
impl NV_ENC_PIC_PARAMS_HEVC {
    #[inline] pub fn constrainedFrame(&self) -> u32 { (self._bitfield_1 >> 0) & 0x1 }
    #[inline] pub fn set_constrainedFrame(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 0)) | (((v as u32) & 0x1) << 0); }
    #[inline] pub fn sliceModeDataUpdate(&self) -> u32 { (self._bitfield_1 >> 1) & 0x1 }
    #[inline] pub fn set_sliceModeDataUpdate(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 1)) | (((v as u32) & 0x1) << 1); }
    #[inline] pub fn ltrMarkFrame(&self) -> u32 { (self._bitfield_1 >> 2) & 0x1 }
    #[inline] pub fn set_ltrMarkFrame(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 2)) | (((v as u32) & 0x1) << 2); }
    #[inline] pub fn ltrUseFrames(&self) -> u32 { (self._bitfield_1 >> 3) & 0x1 }
    #[inline] pub fn set_ltrUseFrames(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 3)) | (((v as u32) & 0x1) << 3); }
    #[inline] pub fn temporalConfigUpdate(&self) -> u32 { (self._bitfield_1 >> 4) & 0x1 }
    #[inline] pub fn set_temporalConfigUpdate(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 4)) | (((v as u32) & 0x1) << 4); }
    #[inline] pub fn reservedBitFields(&self) -> u32 { (self._bitfield_1 >> 5) & 0x7FFFFFF }
    #[inline] pub fn set_reservedBitFields(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x7FFFFFF << 5)) | (((v as u32) & 0x7FFFFFF) << 5); }
}
pub type _NV_ENC_PIC_PARAMS_HEVC = NV_ENC_PIC_PARAMS_HEVC;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_PIC_PARAMS_AV1 {
    pub displayPOCSyntax: u32,
    pub refPicFlag: u32,
    pub temporalId: u32,
    pub forceIntraRefreshWithFrameCnt: u32,
    pub _bitfield_1: u32,
    pub numTileColumns: u32,
    pub numTileRows: u32,
    pub reserved: u32,
    pub tileWidths: *mut u32,
    pub tileHeights: *mut u32,
    pub obuPayloadArrayCnt: u32,
    pub reserved1: u32,
    pub obuPayloadArray: *mut NV_ENC_SEI_PAYLOAD,
    pub filmGrainParams: *mut NV_ENC_FILM_GRAIN_PARAMS_AV1,
    pub ltrMarkFrameIdx: u32,
    pub ltrUseFrameBitmap: u32,
    pub numTemporalLayers: u32,
    pub reserved4: u32,
    pub pMaxCll: *mut CONTENT_LIGHT_LEVEL,
    pub pMasteringDisplay: *mut MASTERING_DISPLAY_INFO,
    pub reserved2: [u32; 242],
    pub reserved3: [*mut ::core::ffi::c_void; 59],
}
impl NV_ENC_PIC_PARAMS_AV1 {
    #[inline] pub fn goldenFrameFlag(&self) -> u32 { (self._bitfield_1 >> 0) & 0x1 }
    #[inline] pub fn set_goldenFrameFlag(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 0)) | (((v as u32) & 0x1) << 0); }
    #[inline] pub fn arfFrameFlag(&self) -> u32 { (self._bitfield_1 >> 1) & 0x1 }
    #[inline] pub fn set_arfFrameFlag(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 1)) | (((v as u32) & 0x1) << 1); }
    #[inline] pub fn arf2FrameFlag(&self) -> u32 { (self._bitfield_1 >> 2) & 0x1 }
    #[inline] pub fn set_arf2FrameFlag(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 2)) | (((v as u32) & 0x1) << 2); }
    #[inline] pub fn bwdFrameFlag(&self) -> u32 { (self._bitfield_1 >> 3) & 0x1 }
    #[inline] pub fn set_bwdFrameFlag(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 3)) | (((v as u32) & 0x1) << 3); }
    #[inline] pub fn overlayFrameFlag(&self) -> u32 { (self._bitfield_1 >> 4) & 0x1 }
    #[inline] pub fn set_overlayFrameFlag(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 4)) | (((v as u32) & 0x1) << 4); }
    #[inline] pub fn showExistingFrameFlag(&self) -> u32 { (self._bitfield_1 >> 5) & 0x1 }
    #[inline] pub fn set_showExistingFrameFlag(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 5)) | (((v as u32) & 0x1) << 5); }
    #[inline] pub fn errorResilientModeFlag(&self) -> u32 { (self._bitfield_1 >> 6) & 0x1 }
    #[inline] pub fn set_errorResilientModeFlag(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 6)) | (((v as u32) & 0x1) << 6); }
    #[inline] pub fn tileConfigUpdate(&self) -> u32 { (self._bitfield_1 >> 7) & 0x1 }
    #[inline] pub fn set_tileConfigUpdate(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 7)) | (((v as u32) & 0x1) << 7); }
    #[inline] pub fn enableCustomTileConfig(&self) -> u32 { (self._bitfield_1 >> 8) & 0x1 }
    #[inline] pub fn set_enableCustomTileConfig(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 8)) | (((v as u32) & 0x1) << 8); }
    #[inline] pub fn filmGrainParamsUpdate(&self) -> u32 { (self._bitfield_1 >> 9) & 0x1 }
    #[inline] pub fn set_filmGrainParamsUpdate(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 9)) | (((v as u32) & 0x1) << 9); }
    #[inline] pub fn ltrMarkFrame(&self) -> u32 { (self._bitfield_1 >> 10) & 0x1 }
    #[inline] pub fn set_ltrMarkFrame(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 10)) | (((v as u32) & 0x1) << 10); }
    #[inline] pub fn ltrUseFrames(&self) -> u32 { (self._bitfield_1 >> 11) & 0x1 }
    #[inline] pub fn set_ltrUseFrames(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 11)) | (((v as u32) & 0x1) << 11); }
    #[inline] pub fn temporalConfigUpdate(&self) -> u32 { (self._bitfield_1 >> 12) & 0x1 }
    #[inline] pub fn set_temporalConfigUpdate(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 12)) | (((v as u32) & 0x1) << 12); }
    #[inline] pub fn reservedBitFields(&self) -> u32 { (self._bitfield_1 >> 13) & 0x7FFFF }
    #[inline] pub fn set_reservedBitFields(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x7FFFF << 13)) | (((v as u32) & 0x7FFFF) << 13); }
}
pub type _NV_ENC_PIC_PARAMS_AV1 = NV_ENC_PIC_PARAMS_AV1;
#[repr(C)]
#[derive(Copy, Clone)]
pub union NV_ENC_CODEC_PIC_PARAMS {
    pub h264PicParams: NV_ENC_PIC_PARAMS_H264,
    pub hevcPicParams: NV_ENC_PIC_PARAMS_HEVC,
    pub av1PicParams: NV_ENC_PIC_PARAMS_AV1,
    pub reserved: [u32; 256],
}
pub type _NV_ENC_CODEC_PIC_PARAMS = NV_ENC_CODEC_PIC_PARAMS;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_PIC_PARAMS {
    pub version: u32,
    pub inputWidth: u32,
    pub inputHeight: u32,
    pub inputPitch: u32,
    pub encodePicFlags: u32,
    pub frameIdx: u32,
    pub inputTimeStamp: u64,
    pub inputDuration: u64,
    pub inputBuffer: NV_ENC_INPUT_PTR,
    pub outputBitstream: NV_ENC_OUTPUT_PTR,
    pub completionEvent: *mut ::core::ffi::c_void,
    pub bufferFmt: NV_ENC_BUFFER_FORMAT,
    pub pictureStruct: NV_ENC_PIC_STRUCT,
    pub pictureType: NV_ENC_PIC_TYPE,
    pub codecPicParams: NV_ENC_CODEC_PIC_PARAMS,
    pub meHintCountsPerBlock: [NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE; 2],
    pub meExternalHints: *mut NVENC_EXTERNAL_ME_HINT,
    pub reserved2: [u32; 7],
    pub reserved5: [*mut ::core::ffi::c_void; 2],
    pub qpDeltaMap: *mut i8,
    pub qpDeltaMapSize: u32,
    pub reservedBitFields: u32,
    pub meHintRefPicDist: [u16; 2],
    pub diffPicNumHint: i32,
    pub alphaBuffer: NV_ENC_INPUT_PTR,
    pub meExternalSbHints: *mut NVENC_EXTERNAL_ME_SB_HINT,
    pub meSbHintsCount: u32,
    pub stateBufferIdx: u32,
    pub outputReconBuffer: NV_ENC_OUTPUT_PTR,
    pub reserved3: [u32; 284],
    pub reserved6: [*mut ::core::ffi::c_void; 57],
}
pub type _NV_ENC_PIC_PARAMS = NV_ENC_PIC_PARAMS;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_MEONLY_PARAMS {
    pub version: u32,
    pub inputWidth: u32,
    pub inputHeight: u32,
    pub reserved: u32,
    pub inputBuffer: NV_ENC_INPUT_PTR,
    pub referenceFrame: NV_ENC_INPUT_PTR,
    pub mvBuffer: NV_ENC_OUTPUT_PTR,
    pub reserved2: u32,
    pub bufferFmt: NV_ENC_BUFFER_FORMAT,
    pub completionEvent: *mut ::core::ffi::c_void,
    pub viewID: u32,
    pub meHintCountsPerBlock: [NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE; 2],
    pub meExternalHints: *mut NVENC_EXTERNAL_ME_HINT,
    pub reserved1: [u32; 241],
    pub reserved3: [*mut ::core::ffi::c_void; 59],
}
pub type _NV_ENC_MEONLY_PARAMS = NV_ENC_MEONLY_PARAMS;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_LOCK_BITSTREAM {
    pub version: u32,
    pub _bitfield_1: u32,
    pub outputBitstream: *mut ::core::ffi::c_void,
    pub sliceOffsets: *mut u32,
    pub frameIdx: u32,
    pub hwEncodeStatus: u32,
    pub numSlices: u32,
    pub bitstreamSizeInBytes: u32,
    pub outputTimeStamp: u64,
    pub outputDuration: u64,
    pub bitstreamBufferPtr: *mut ::core::ffi::c_void,
    pub pictureType: NV_ENC_PIC_TYPE,
    pub pictureStruct: NV_ENC_PIC_STRUCT,
    pub frameAvgQP: u32,
    pub frameSatd: u32,
    pub ltrFrameIdx: u32,
    pub ltrFrameBitmap: u32,
    pub temporalId: u32,
    pub intraMBCount: u32,
    pub interMBCount: u32,
    pub averageMVX: i32,
    pub averageMVY: i32,
    pub alphaLayerSizeInBytes: u32,
    pub outputStatsPtrSize: u32,
    pub reserved: u32,
    pub outputStatsPtr: *mut ::core::ffi::c_void,
    pub frameIdxDisplay: u32,
    pub reserved1: [u32; 219],
    pub reserved2: [*mut ::core::ffi::c_void; 63],
    pub reservedInternal: [u32; 8],
}
impl NV_ENC_LOCK_BITSTREAM {
    #[inline] pub fn doNotWait(&self) -> u32 { (self._bitfield_1 >> 0) & 0x1 }
    #[inline] pub fn set_doNotWait(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 0)) | (((v as u32) & 0x1) << 0); }
    #[inline] pub fn ltrFrame(&self) -> u32 { (self._bitfield_1 >> 1) & 0x1 }
    #[inline] pub fn set_ltrFrame(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 1)) | (((v as u32) & 0x1) << 1); }
    #[inline] pub fn getRCStats(&self) -> u32 { (self._bitfield_1 >> 2) & 0x1 }
    #[inline] pub fn set_getRCStats(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 2)) | (((v as u32) & 0x1) << 2); }
    #[inline] pub fn reservedBitFields(&self) -> u32 { (self._bitfield_1 >> 3) & 0x1FFFFFFF }
    #[inline] pub fn set_reservedBitFields(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1FFFFFFF << 3)) | (((v as u32) & 0x1FFFFFFF) << 3); }
}
pub type _NV_ENC_LOCK_BITSTREAM = NV_ENC_LOCK_BITSTREAM;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_LOCK_INPUT_BUFFER {
    pub version: u32,
    pub _bitfield_1: u32,
    pub inputBuffer: NV_ENC_INPUT_PTR,
    pub bufferDataPtr: *mut ::core::ffi::c_void,
    pub pitch: u32,
    pub reserved1: [u32; 251],
    pub reserved2: [*mut ::core::ffi::c_void; 64],
}
impl NV_ENC_LOCK_INPUT_BUFFER {
    #[inline] pub fn doNotWait(&self) -> u32 { (self._bitfield_1 >> 0) & 0x1 }
    #[inline] pub fn set_doNotWait(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 0)) | (((v as u32) & 0x1) << 0); }
    #[inline] pub fn reservedBitFields(&self) -> u32 { (self._bitfield_1 >> 1) & 0x7FFFFFFF }
    #[inline] pub fn set_reservedBitFields(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x7FFFFFFF << 1)) | (((v as u32) & 0x7FFFFFFF) << 1); }
}
pub type _NV_ENC_LOCK_INPUT_BUFFER = NV_ENC_LOCK_INPUT_BUFFER;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_MAP_INPUT_RESOURCE {
    pub version: u32,
    pub subResourceIndex: u32,
    pub inputResource: *mut ::core::ffi::c_void,
    pub registeredResource: NV_ENC_REGISTERED_PTR,
    pub mappedResource: NV_ENC_INPUT_PTR,
    pub mappedBufferFmt: NV_ENC_BUFFER_FORMAT,
    pub reserved1: [u32; 251],
    pub reserved2: [*mut ::core::ffi::c_void; 63],
}
pub type _NV_ENC_MAP_INPUT_RESOURCE = NV_ENC_MAP_INPUT_RESOURCE;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_INPUT_RESOURCE_OPENGL_TEX {
    pub texture: u32,
    pub target: u32,
}
pub type _NV_ENC_INPUT_RESOURCE_OPENGL_TEX = NV_ENC_INPUT_RESOURCE_OPENGL_TEX;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_FENCE_POINT_D3D12 {
    pub version: u32,
    pub reserved: u32,
    pub pFence: *mut ::core::ffi::c_void,
    pub waitValue: u64,
    pub signalValue: u64,
    pub _bitfield_1: u32,
    pub reserved1: [u32; 7],
}
impl NV_ENC_FENCE_POINT_D3D12 {
    #[inline] pub fn bWait(&self) -> u32 { (self._bitfield_1 >> 0) & 0x1 }
    #[inline] pub fn set_bWait(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 0)) | (((v as u32) & 0x1) << 0); }
    #[inline] pub fn bSignal(&self) -> u32 { (self._bitfield_1 >> 1) & 0x1 }
    #[inline] pub fn set_bSignal(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 1)) | (((v as u32) & 0x1) << 1); }
    #[inline] pub fn reservedBitField(&self) -> u32 { (self._bitfield_1 >> 2) & 0x3FFFFFFF }
    #[inline] pub fn set_reservedBitField(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x3FFFFFFF << 2)) | (((v as u32) & 0x3FFFFFFF) << 2); }
}
pub type _NV_ENC_FENCE_POINT_D3D12 = NV_ENC_FENCE_POINT_D3D12;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_INPUT_RESOURCE_D3D12 {
    pub version: u32,
    pub reserved: u32,
    pub pInputBuffer: NV_ENC_INPUT_PTR,
    pub inputFencePoint: NV_ENC_FENCE_POINT_D3D12,
    pub reserved1: [u32; 16],
    pub reserved2: [*mut ::core::ffi::c_void; 16],
}
pub type _NV_ENC_INPUT_RESOURCE_D3D12 = NV_ENC_INPUT_RESOURCE_D3D12;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_OUTPUT_RESOURCE_D3D12 {
    pub version: u32,
    pub reserved: u32,
    pub pOutputBuffer: NV_ENC_INPUT_PTR,
    pub outputFencePoint: NV_ENC_FENCE_POINT_D3D12,
    pub reserved1: [u32; 16],
    pub reserved2: [*mut ::core::ffi::c_void; 16],
}
pub type _NV_ENC_OUTPUT_RESOURCE_D3D12 = NV_ENC_OUTPUT_RESOURCE_D3D12;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_REGISTER_RESOURCE {
    pub version: u32,
    pub resourceType: NV_ENC_INPUT_RESOURCE_TYPE,
    pub width: u32,
    pub height: u32,
    pub pitch: u32,
    pub subResourceIndex: u32,
    pub resourceToRegister: *mut ::core::ffi::c_void,
    pub registeredResource: NV_ENC_REGISTERED_PTR,
    pub bufferFormat: NV_ENC_BUFFER_FORMAT,
    pub bufferUsage: NV_ENC_BUFFER_USAGE,
    pub pInputFencePoint: *mut NV_ENC_FENCE_POINT_D3D12,
    pub chromaOffset: [u32; 2],
    pub chromaOffsetIn: [u32; 2],
    pub reserved1: [u32; 244],
    pub reserved2: [*mut ::core::ffi::c_void; 61],
}
pub type _NV_ENC_REGISTER_RESOURCE = NV_ENC_REGISTER_RESOURCE;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_STAT {
    pub version: u32,
    pub reserved: u32,
    pub outputBitStream: NV_ENC_OUTPUT_PTR,
    pub bitStreamSize: u32,
    pub picType: u32,
    pub lastValidByteOffset: u32,
    pub sliceOffsets: [u32; 16],
    pub picIdx: u32,
    pub frameAvgQP: u32,
    pub _bitfield_1: u32,
    pub ltrFrameIdx: u32,
    pub intraMBCount: u32,
    pub interMBCount: u32,
    pub averageMVX: i32,
    pub averageMVY: i32,
    pub reserved1: [u32; 227],
    pub reserved2: [*mut ::core::ffi::c_void; 64],
}
impl NV_ENC_STAT {
    #[inline] pub fn ltrFrame(&self) -> u32 { (self._bitfield_1 >> 0) & 0x1 }
    #[inline] pub fn set_ltrFrame(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x1 << 0)) | (((v as u32) & 0x1) << 0); }
    #[inline] pub fn reservedBitFields(&self) -> u32 { (self._bitfield_1 >> 1) & 0x7FFFFFFF }
    #[inline] pub fn set_reservedBitFields(&mut self, v: u32) { self._bitfield_1 = (self._bitfield_1 & !(0x7FFFFFFF << 1)) | (((v as u32) & 0x7FFFFFFF) << 1); }
}
pub type _NV_ENC_STAT = NV_ENC_STAT;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_SEQUENCE_PARAM_PAYLOAD {
    pub version: u32,
    pub inBufferSize: u32,
    pub spsId: u32,
    pub ppsId: u32,
    pub spsppsBuffer: *mut ::core::ffi::c_void,
    pub outSPSPPSPayloadSize: *mut u32,
    pub reserved: [u32; 250],
    pub reserved2: [*mut ::core::ffi::c_void; 64],
}
pub type _NV_ENC_SEQUENCE_PARAM_PAYLOAD = NV_ENC_SEQUENCE_PARAM_PAYLOAD;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_EVENT_PARAMS {
    pub version: u32,
    pub reserved: u32,
    pub completionEvent: *mut ::core::ffi::c_void,
    pub reserved1: [u32; 254],
    pub reserved2: [*mut ::core::ffi::c_void; 64],
}
pub type _NV_ENC_EVENT_PARAMS = NV_ENC_EVENT_PARAMS;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS {
    pub version: u32,
    pub deviceType: NV_ENC_DEVICE_TYPE,
    pub device: *mut ::core::ffi::c_void,
    pub reserved: *mut ::core::ffi::c_void,
    pub apiVersion: u32,
    pub reserved1: [u32; 253],
    pub reserved2: [*mut ::core::ffi::c_void; 64],
}
pub type _NV_ENC_OPEN_ENCODE_SESSIONEX_PARAMS = NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS;
pub type PNVENCOPENENCODESESSION = ::core::option::Option<unsafe extern "system" fn(device: *mut ::core::ffi::c_void, deviceType: u32, encoder: *mut *mut ::core::ffi::c_void) -> NVENCSTATUS>;
pub type PNVENCGETENCODEGUIDCOUNT = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, encodeGUIDCount: *mut u32) -> NVENCSTATUS>;
pub type PNVENCGETENCODEGUIDS = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, GUIDs: *mut GUID, guidArraySize: u32, GUIDCount: *mut u32) -> NVENCSTATUS>;
pub type PNVENCGETENCODEPROFILEGUIDCOUNT = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, encodeGUID: GUID, encodeProfileGUIDCount: *mut u32) -> NVENCSTATUS>;
pub type PNVENCGETENCODEPROFILEGUIDS = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, encodeGUID: GUID, profileGUIDs: *mut GUID, guidArraySize: u32, GUIDCount: *mut u32) -> NVENCSTATUS>;
pub type PNVENCGETINPUTFORMATCOUNT = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, encodeGUID: GUID, inputFmtCount: *mut u32) -> NVENCSTATUS>;
pub type PNVENCGETINPUTFORMATS = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, encodeGUID: GUID, inputFmts: *mut NV_ENC_BUFFER_FORMAT, inputFmtArraySize: u32, inputFmtCount: *mut u32) -> NVENCSTATUS>;
pub type PNVENCGETENCODECAPS = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, encodeGUID: GUID, capsParam: *mut NV_ENC_CAPS_PARAM, capsVal: *mut i32) -> NVENCSTATUS>;
pub type PNVENCGETENCODEPRESETCOUNT = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, encodeGUID: GUID, encodePresetGUIDCount: *mut u32) -> NVENCSTATUS>;
pub type PNVENCGETENCODEPRESETGUIDS = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, encodeGUID: GUID, presetGUIDs: *mut GUID, guidArraySize: u32, encodePresetGUIDCount: *mut u32) -> NVENCSTATUS>;
pub type PNVENCGETENCODEPRESETCONFIG = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, encodeGUID: GUID, presetGUID: GUID, presetConfig: *mut NV_ENC_PRESET_CONFIG) -> NVENCSTATUS>;
pub type PNVENCGETENCODEPRESETCONFIGEX = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, encodeGUID: GUID, presetGUID: GUID, tuningInfo: NV_ENC_TUNING_INFO, presetConfig: *mut NV_ENC_PRESET_CONFIG) -> NVENCSTATUS>;
pub type PNVENCINITIALIZEENCODER = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, createEncodeParams: *mut NV_ENC_INITIALIZE_PARAMS) -> NVENCSTATUS>;
pub type PNVENCCREATEINPUTBUFFER = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, createInputBufferParams: *mut NV_ENC_CREATE_INPUT_BUFFER) -> NVENCSTATUS>;
pub type PNVENCDESTROYINPUTBUFFER = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, inputBuffer: NV_ENC_INPUT_PTR) -> NVENCSTATUS>;
pub type PNVENCCREATEBITSTREAMBUFFER = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, createBitstreamBufferParams: *mut NV_ENC_CREATE_BITSTREAM_BUFFER) -> NVENCSTATUS>;
pub type PNVENCDESTROYBITSTREAMBUFFER = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, bitstreamBuffer: NV_ENC_OUTPUT_PTR) -> NVENCSTATUS>;
pub type PNVENCENCODEPICTURE = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, encodePicParams: *mut NV_ENC_PIC_PARAMS) -> NVENCSTATUS>;
pub type PNVENCLOCKBITSTREAM = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, lockBitstreamBufferParams: *mut NV_ENC_LOCK_BITSTREAM) -> NVENCSTATUS>;
pub type PNVENCUNLOCKBITSTREAM = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, bitstreamBuffer: NV_ENC_OUTPUT_PTR) -> NVENCSTATUS>;
pub type PNVENCLOCKINPUTBUFFER = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, lockInputBufferParams: *mut NV_ENC_LOCK_INPUT_BUFFER) -> NVENCSTATUS>;
pub type PNVENCUNLOCKINPUTBUFFER = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, inputBuffer: NV_ENC_INPUT_PTR) -> NVENCSTATUS>;
pub type PNVENCGETENCODESTATS = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, encodeStats: *mut NV_ENC_STAT) -> NVENCSTATUS>;
pub type PNVENCGETSEQUENCEPARAMS = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, sequenceParamPayload: *mut NV_ENC_SEQUENCE_PARAM_PAYLOAD) -> NVENCSTATUS>;
pub type PNVENCREGISTERASYNCEVENT = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, eventParams: *mut NV_ENC_EVENT_PARAMS) -> NVENCSTATUS>;
pub type PNVENCUNREGISTERASYNCEVENT = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, eventParams: *mut NV_ENC_EVENT_PARAMS) -> NVENCSTATUS>;
pub type PNVENCMAPINPUTRESOURCE = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, mapInputResParams: *mut NV_ENC_MAP_INPUT_RESOURCE) -> NVENCSTATUS>;
pub type PNVENCUNMAPINPUTRESOURCE = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, mappedInputBuffer: NV_ENC_INPUT_PTR) -> NVENCSTATUS>;
pub type PNVENCDESTROYENCODER = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void) -> NVENCSTATUS>;
pub type PNVENCINVALIDATEREFFRAMES = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, invalidRefFrameTimeStamp: u64) -> NVENCSTATUS>;
pub type PNVENCOPENENCODESESSIONEX = ::core::option::Option<unsafe extern "system" fn(openSessionExParams: *mut NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS, encoder: *mut *mut ::core::ffi::c_void) -> NVENCSTATUS>;
pub type PNVENCREGISTERRESOURCE = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, registerResParams: *mut NV_ENC_REGISTER_RESOURCE) -> NVENCSTATUS>;
pub type PNVENCUNREGISTERRESOURCE = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, registeredRes: NV_ENC_REGISTERED_PTR) -> NVENCSTATUS>;
pub type PNVENCRECONFIGUREENCODER = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, reInitEncodeParams: *mut NV_ENC_RECONFIGURE_PARAMS) -> NVENCSTATUS>;
pub type PNVENCCREATEMVBUFFER = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, createMVBufferParams: *mut NV_ENC_CREATE_MV_BUFFER) -> NVENCSTATUS>;
pub type PNVENCDESTROYMVBUFFER = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, mvBuffer: NV_ENC_OUTPUT_PTR) -> NVENCSTATUS>;
pub type PNVENCRUNMOTIONESTIMATIONONLY = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, meOnlyParams: *mut NV_ENC_MEONLY_PARAMS) -> NVENCSTATUS>;
pub type PNVENCGETLASTERROR = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void) -> *const ::core::ffi::c_char>;
pub type PNVENCSETIOCUDASTREAMS = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, inputStream: NV_ENC_CUSTREAM_PTR, outputStream: NV_ENC_CUSTREAM_PTR) -> NVENCSTATUS>;
pub type PNVENCGETSEQUENCEPARAMEX = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, encInitParams: *mut NV_ENC_INITIALIZE_PARAMS, sequenceParamPayload: *mut NV_ENC_SEQUENCE_PARAM_PAYLOAD) -> NVENCSTATUS>;
pub type PNVENCRESTOREENCODERSTATE = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, restoreState: *mut NV_ENC_RESTORE_ENCODER_STATE_PARAMS) -> NVENCSTATUS>;
pub type PNVENCLOOKAHEADPICTURE = ::core::option::Option<unsafe extern "system" fn(encoder: *mut ::core::ffi::c_void, lookaheadParams: *mut NV_ENC_LOOKAHEAD_PIC_PARAMS) -> NVENCSTATUS>;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct NV_ENCODE_API_FUNCTION_LIST {
    pub version: u32,
    pub reserved: u32,
    pub nvEncOpenEncodeSession: PNVENCOPENENCODESESSION,
    pub nvEncGetEncodeGUIDCount: PNVENCGETENCODEGUIDCOUNT,
    pub nvEncGetEncodeProfileGUIDCount: PNVENCGETENCODEPROFILEGUIDCOUNT,
    pub nvEncGetEncodeProfileGUIDs: PNVENCGETENCODEPROFILEGUIDS,
    pub nvEncGetEncodeGUIDs: PNVENCGETENCODEGUIDS,
    pub nvEncGetInputFormatCount: PNVENCGETINPUTFORMATCOUNT,
    pub nvEncGetInputFormats: PNVENCGETINPUTFORMATS,
    pub nvEncGetEncodeCaps: PNVENCGETENCODECAPS,
    pub nvEncGetEncodePresetCount: PNVENCGETENCODEPRESETCOUNT,
    pub nvEncGetEncodePresetGUIDs: PNVENCGETENCODEPRESETGUIDS,
    pub nvEncGetEncodePresetConfig: PNVENCGETENCODEPRESETCONFIG,
    pub nvEncInitializeEncoder: PNVENCINITIALIZEENCODER,
    pub nvEncCreateInputBuffer: PNVENCCREATEINPUTBUFFER,
    pub nvEncDestroyInputBuffer: PNVENCDESTROYINPUTBUFFER,
    pub nvEncCreateBitstreamBuffer: PNVENCCREATEBITSTREAMBUFFER,
    pub nvEncDestroyBitstreamBuffer: PNVENCDESTROYBITSTREAMBUFFER,
    pub nvEncEncodePicture: PNVENCENCODEPICTURE,
    pub nvEncLockBitstream: PNVENCLOCKBITSTREAM,
    pub nvEncUnlockBitstream: PNVENCUNLOCKBITSTREAM,
    pub nvEncLockInputBuffer: PNVENCLOCKINPUTBUFFER,
    pub nvEncUnlockInputBuffer: PNVENCUNLOCKINPUTBUFFER,
    pub nvEncGetEncodeStats: PNVENCGETENCODESTATS,
    pub nvEncGetSequenceParams: PNVENCGETSEQUENCEPARAMS,
    pub nvEncRegisterAsyncEvent: PNVENCREGISTERASYNCEVENT,
    pub nvEncUnregisterAsyncEvent: PNVENCUNREGISTERASYNCEVENT,
    pub nvEncMapInputResource: PNVENCMAPINPUTRESOURCE,
    pub nvEncUnmapInputResource: PNVENCUNMAPINPUTRESOURCE,
    pub nvEncDestroyEncoder: PNVENCDESTROYENCODER,
    pub nvEncInvalidateRefFrames: PNVENCINVALIDATEREFFRAMES,
    pub nvEncOpenEncodeSessionEx: PNVENCOPENENCODESESSIONEX,
    pub nvEncRegisterResource: PNVENCREGISTERRESOURCE,
    pub nvEncUnregisterResource: PNVENCUNREGISTERRESOURCE,
    pub nvEncReconfigureEncoder: PNVENCRECONFIGUREENCODER,
    pub reserved1: *mut ::core::ffi::c_void,
    pub nvEncCreateMVBuffer: PNVENCCREATEMVBUFFER,
    pub nvEncDestroyMVBuffer: PNVENCDESTROYMVBUFFER,
    pub nvEncRunMotionEstimationOnly: PNVENCRUNMOTIONESTIMATIONONLY,
    pub nvEncGetLastErrorString: PNVENCGETLASTERROR,
    pub nvEncSetIOCudaStreams: PNVENCSETIOCUDASTREAMS,
    pub nvEncGetEncodePresetConfigEx: PNVENCGETENCODEPRESETCONFIGEX,
    pub nvEncGetSequenceParamEx: PNVENCGETSEQUENCEPARAMEX,
    pub nvEncRestoreEncoderState: PNVENCRESTOREENCODERSTATE,
    pub nvEncLookaheadPicture: PNVENCLOOKAHEADPICTURE,
    pub reserved2: [*mut ::core::ffi::c_void; 275],
}
pub type _NV_ENCODE_API_FUNCTION_LIST = NV_ENCODE_API_FUNCTION_LIST;
pub const NV_ENC_CODEC_H264_GUID: GUID = GUID { Data1: 0x6BC82762, Data2: 0x4E63, Data3: 0x4CA4, Data4: [0xAA, 0x85, 0x1E, 0x50, 0xF3, 0x21, 0xF6, 0xBF] };
pub const NV_ENC_CODEC_HEVC_GUID: GUID = GUID { Data1: 0x790CDC88, Data2: 0x4522, Data3: 0x4D7B, Data4: [0x94, 0x25, 0xBD, 0xA9, 0x97, 0x5F, 0x76, 0x03] };
pub const NV_ENC_CODEC_AV1_GUID: GUID = GUID { Data1: 0x0A352289, Data2: 0x0AA7, Data3: 0x4759, Data4: [0x86, 0x2D, 0x5D, 0x15, 0xCD, 0x16, 0xD2, 0x54] };
pub const NV_ENC_CODEC_PROFILE_AUTOSELECT_GUID: GUID = GUID { Data1: 0xBFD6F8E7, Data2: 0x233C, Data3: 0x4341, Data4: [0x8B, 0x3E, 0x48, 0x18, 0x52, 0x38, 0x03, 0xF4] };
pub const NV_ENC_H264_PROFILE_BASELINE_GUID: GUID = GUID { Data1: 0x0727BCAA, Data2: 0x78C4, Data3: 0x4C83, Data4: [0x8C, 0x2F, 0xEF, 0x3D, 0xFF, 0x26, 0x7C, 0x6A] };
pub const NV_ENC_H264_PROFILE_MAIN_GUID: GUID = GUID { Data1: 0x60B5C1D4, Data2: 0x67FE, Data3: 0x4790, Data4: [0x94, 0xD5, 0xC4, 0x72, 0x6D, 0x7B, 0x6E, 0x6D] };
pub const NV_ENC_H264_PROFILE_HIGH_GUID: GUID = GUID { Data1: 0xE7CBC309, Data2: 0x4F7A, Data3: 0x4B89, Data4: [0xAF, 0x2A, 0xD5, 0x37, 0xC9, 0x2B, 0xE3, 0x10] };
pub const NV_ENC_H264_PROFILE_HIGH_10_GUID: GUID = GUID { Data1: 0x8F0C337E, Data2: 0x186C, Data3: 0x48E9, Data4: [0xA6, 0x9D, 0x7A, 0x83, 0x34, 0x08, 0x97, 0x58] };
pub const NV_ENC_H264_PROFILE_HIGH_422_GUID: GUID = GUID { Data1: 0xFF3242E9, Data2: 0x613C, Data3: 0x4295, Data4: [0xA1, 0xE8, 0x2A, 0x7F, 0xE9, 0x4D, 0x81, 0x33] };
pub const NV_ENC_H264_PROFILE_HIGH_444_GUID: GUID = GUID { Data1: 0x7AC663CB, Data2: 0xA598, Data3: 0x4960, Data4: [0xB8, 0x44, 0x33, 0x9B, 0x26, 0x1A, 0x7D, 0x52] };
pub const NV_ENC_H264_PROFILE_STEREO_GUID: GUID = GUID { Data1: 0x40847BF5, Data2: 0x33F7, Data3: 0x4601, Data4: [0x90, 0x84, 0xE8, 0xFE, 0x3C, 0x1D, 0xB8, 0xB7] };
pub const NV_ENC_H264_PROFILE_PROGRESSIVE_HIGH_GUID: GUID = GUID { Data1: 0xB405AFAC, Data2: 0xF32B, Data3: 0x417B, Data4: [0x89, 0xC4, 0x9A, 0xBE, 0xED, 0x3E, 0x59, 0x78] };
pub const NV_ENC_H264_PROFILE_CONSTRAINED_HIGH_GUID: GUID = GUID { Data1: 0xAEC1BD87, Data2: 0xE85B, Data3: 0x48F2, Data4: [0x84, 0xC3, 0x98, 0xBC, 0xA6, 0x28, 0x50, 0x72] };
pub const NV_ENC_HEVC_PROFILE_MAIN_GUID: GUID = GUID { Data1: 0xB514C39A, Data2: 0xB55B, Data3: 0x40FA, Data4: [0x87, 0x8F, 0xF1, 0x25, 0x3B, 0x4D, 0xFD, 0xEC] };
pub const NV_ENC_HEVC_PROFILE_MAIN10_GUID: GUID = GUID { Data1: 0xFA4D2B6C, Data2: 0x3A5B, Data3: 0x411A, Data4: [0x80, 0x18, 0x0A, 0x3F, 0x5E, 0x3C, 0x9B, 0xE5] };
pub const NV_ENC_HEVC_PROFILE_FREXT_GUID: GUID = GUID { Data1: 0x51EC32B5, Data2: 0x1B4C, Data3: 0x453C, Data4: [0x9C, 0xBD, 0xB6, 0x16, 0xBD, 0x62, 0x13, 0x41] };
pub const NV_ENC_AV1_PROFILE_MAIN_GUID: GUID = GUID { Data1: 0x5F2A39F5, Data2: 0xF14E, Data3: 0x4F95, Data4: [0x9A, 0x9E, 0xB7, 0x6D, 0x56, 0x8F, 0xCF, 0x97] };
pub const NV_ENC_PRESET_P1_GUID: GUID = GUID { Data1: 0xFC0A8D3E, Data2: 0x45F8, Data3: 0x4CF8, Data4: [0x80, 0xC7, 0x29, 0x88, 0x71, 0x59, 0x0E, 0xBF] };
pub const NV_ENC_PRESET_P2_GUID: GUID = GUID { Data1: 0xF581CFB8, Data2: 0x88D6, Data3: 0x4381, Data4: [0x93, 0xF0, 0xDF, 0x13, 0xF9, 0xC2, 0x7D, 0xAB] };
pub const NV_ENC_PRESET_P3_GUID: GUID = GUID { Data1: 0x36850110, Data2: 0x3A07, Data3: 0x441F, Data4: [0x94, 0xD5, 0x36, 0x70, 0x63, 0x1F, 0x91, 0xF6] };
pub const NV_ENC_PRESET_P4_GUID: GUID = GUID { Data1: 0x90A7B826, Data2: 0xDF06, Data3: 0x4862, Data4: [0xB9, 0xD2, 0xCD, 0x6D, 0x73, 0xA0, 0x86, 0x81] };
pub const NV_ENC_PRESET_P5_GUID: GUID = GUID { Data1: 0x21C6E6B4, Data2: 0x297A, Data3: 0x4CBA, Data4: [0x99, 0x8F, 0xB6, 0xCB, 0xDE, 0x72, 0xAD, 0xE3] };
pub const NV_ENC_PRESET_P6_GUID: GUID = GUID { Data1: 0x8E75C279, Data2: 0x6299, Data3: 0x4AB6, Data4: [0x83, 0x02, 0x0B, 0x21, 0x5A, 0x33, 0x5C, 0xF5] };
pub const NV_ENC_PRESET_P7_GUID: GUID = GUID { Data1: 0x84848C12, Data2: 0x6F71, Data3: 0x4C13, Data4: [0x93, 0x1B, 0x53, 0xE2, 0x83, 0xF5, 0x79, 0x74] };
pub type PNVENCODEAPICREATEINSTANCE = unsafe extern "system" fn(functionList: *mut NV_ENCODE_API_FUNCTION_LIST) -> NVENCSTATUS;
pub type PNVENCODEAPIGETMAXSUPPORTEDVERSION = unsafe extern "system" fn(version: *mut u32) -> NVENCSTATUS;

const _: () = {
    assert!(::core::mem::size_of::<GUID>() == 16);
    assert!(::core::mem::align_of::<GUID>() == 4);
    assert!(::core::mem::size_of::<NVENC_RECT>() == 16);
    assert!(::core::mem::align_of::<NVENC_RECT>() == 4);
    assert!(::core::mem::size_of::<NV_ENC_CAPS_PARAM>() == 256);
    assert!(::core::mem::align_of::<NV_ENC_CAPS_PARAM>() == 4);
    assert!(::core::mem::size_of::<NV_ENC_RESTORE_ENCODER_STATE_PARAMS>() == 800);
    assert!(::core::mem::align_of::<NV_ENC_RESTORE_ENCODER_STATE_PARAMS>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_OUTPUT_STATS_BLOCK>() == 64);
    assert!(::core::mem::align_of::<NV_ENC_OUTPUT_STATS_BLOCK>() == 4);
    assert!(::core::mem::size_of::<NV_ENC_OUTPUT_STATS_ROW>() == 64);
    assert!(::core::mem::align_of::<NV_ENC_OUTPUT_STATS_ROW>() == 4);
    assert!(::core::mem::size_of::<NV_ENC_ENCODE_OUT_PARAMS>() == 256);
    assert!(::core::mem::align_of::<NV_ENC_ENCODE_OUT_PARAMS>() == 4);
    assert!(::core::mem::size_of::<NV_ENC_LOOKAHEAD_PIC_PARAMS>() == 784);
    assert!(::core::mem::align_of::<NV_ENC_LOOKAHEAD_PIC_PARAMS>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_CREATE_INPUT_BUFFER>() == 776);
    assert!(::core::mem::align_of::<NV_ENC_CREATE_INPUT_BUFFER>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_CREATE_BITSTREAM_BUFFER>() == 776);
    assert!(::core::mem::align_of::<NV_ENC_CREATE_BITSTREAM_BUFFER>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_MVECTOR>() == 4);
    assert!(::core::mem::align_of::<NV_ENC_MVECTOR>() == 2);
    assert!(::core::mem::size_of::<NV_ENC_H264_MV_DATA>() == 24);
    assert!(::core::mem::align_of::<NV_ENC_H264_MV_DATA>() == 4);
    assert!(::core::mem::size_of::<NV_ENC_HEVC_MV_DATA>() == 20);
    assert!(::core::mem::align_of::<NV_ENC_HEVC_MV_DATA>() == 2);
    assert!(::core::mem::size_of::<NV_ENC_CREATE_MV_BUFFER>() == 1536);
    assert!(::core::mem::align_of::<NV_ENC_CREATE_MV_BUFFER>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_QP>() == 12);
    assert!(::core::mem::align_of::<NV_ENC_QP>() == 4);
    assert!(::core::mem::size_of::<NV_ENC_RC_PARAMS>() == 128);
    assert!(::core::mem::align_of::<NV_ENC_RC_PARAMS>() == 4);
    assert!(::core::mem::size_of::<NV_ENC_CLOCK_TIMESTAMP_SET>() == 8);
    assert!(::core::mem::align_of::<NV_ENC_CLOCK_TIMESTAMP_SET>() == 4);
    assert!(::core::mem::size_of::<NV_ENC_TIME_CODE>() == 32);
    assert!(::core::mem::align_of::<NV_ENC_TIME_CODE>() == 4);
    assert!(::core::mem::size_of::<HEVC_3D_REFERENCE_DISPLAY_INFO>() == 960);
    assert!(::core::mem::align_of::<HEVC_3D_REFERENCE_DISPLAY_INFO>() == 4);
    assert!(::core::mem::size_of::<CHROMA_POINTS>() == 4);
    assert!(::core::mem::align_of::<CHROMA_POINTS>() == 2);
    assert!(::core::mem::size_of::<MASTERING_DISPLAY_INFO>() == 24);
    assert!(::core::mem::align_of::<MASTERING_DISPLAY_INFO>() == 4);
    assert!(::core::mem::size_of::<CONTENT_LIGHT_LEVEL>() == 4);
    assert!(::core::mem::align_of::<CONTENT_LIGHT_LEVEL>() == 2);
    assert!(::core::mem::size_of::<NV_ENC_CONFIG_H264_VUI_PARAMETERS>() == 112);
    assert!(::core::mem::align_of::<NV_ENC_CONFIG_H264_VUI_PARAMETERS>() == 4);
    assert!(::core::mem::size_of::<NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE>() == 16);
    assert!(::core::mem::align_of::<NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE>() == 4);
    assert!(::core::mem::size_of::<NVENC_EXTERNAL_ME_HINT>() == 4);
    assert!(::core::mem::align_of::<NVENC_EXTERNAL_ME_HINT>() == 4);
    assert!(::core::mem::size_of::<NVENC_EXTERNAL_ME_SB_HINT>() == 6);
    assert!(::core::mem::align_of::<NVENC_EXTERNAL_ME_SB_HINT>() == 2);
    assert!(::core::mem::size_of::<NV_ENC_CONFIG_H264>() == 1792);
    assert!(::core::mem::align_of::<NV_ENC_CONFIG_H264>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_CONFIG_HEVC>() == 1560);
    assert!(::core::mem::align_of::<NV_ENC_CONFIG_HEVC>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_FILM_GRAIN_PARAMS_AV1>() == 156);
    assert!(::core::mem::align_of::<NV_ENC_FILM_GRAIN_PARAMS_AV1>() == 4);
    assert!(::core::mem::size_of::<NV_ENC_CONFIG_AV1>() == 1552);
    assert!(::core::mem::align_of::<NV_ENC_CONFIG_AV1>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_CONFIG_H264_MEONLY>() == 1536);
    assert!(::core::mem::align_of::<NV_ENC_CONFIG_H264_MEONLY>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_CONFIG_HEVC_MEONLY>() == 1536);
    assert!(::core::mem::align_of::<NV_ENC_CONFIG_HEVC_MEONLY>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_CODEC_CONFIG>() == 1792);
    assert!(::core::mem::align_of::<NV_ENC_CODEC_CONFIG>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_CONFIG>() == 3584);
    assert!(::core::mem::align_of::<NV_ENC_CONFIG>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_INITIALIZE_PARAMS>() == 1800);
    assert!(::core::mem::align_of::<NV_ENC_INITIALIZE_PARAMS>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_RECONFIGURE_PARAMS>() == 1816);
    assert!(::core::mem::align_of::<NV_ENC_RECONFIGURE_PARAMS>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_PRESET_CONFIG>() == 5128);
    assert!(::core::mem::align_of::<NV_ENC_PRESET_CONFIG>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_PIC_PARAMS_MVC>() == 128);
    assert!(::core::mem::align_of::<NV_ENC_PIC_PARAMS_MVC>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_PIC_PARAMS_H264_EXT>() == 128);
    assert!(::core::mem::align_of::<NV_ENC_PIC_PARAMS_H264_EXT>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_SEI_PAYLOAD>() == 16);
    assert!(::core::mem::align_of::<NV_ENC_SEI_PAYLOAD>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_PIC_PARAMS_H264>() == 1536);
    assert!(::core::mem::align_of::<NV_ENC_PIC_PARAMS_H264>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_PIC_PARAMS_HEVC>() == 1536);
    assert!(::core::mem::align_of::<NV_ENC_PIC_PARAMS_HEVC>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_PIC_PARAMS_AV1>() == 1544);
    assert!(::core::mem::align_of::<NV_ENC_PIC_PARAMS_AV1>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_CODEC_PIC_PARAMS>() == 1544);
    assert!(::core::mem::align_of::<NV_ENC_CODEC_PIC_PARAMS>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_PIC_PARAMS>() == 3360);
    assert!(::core::mem::align_of::<NV_ENC_PIC_PARAMS>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_MEONLY_PARAMS>() == 1544);
    assert!(::core::mem::align_of::<NV_ENC_MEONLY_PARAMS>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_LOCK_BITSTREAM>() == 1544);
    assert!(::core::mem::align_of::<NV_ENC_LOCK_BITSTREAM>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_LOCK_INPUT_BUFFER>() == 1544);
    assert!(::core::mem::align_of::<NV_ENC_LOCK_INPUT_BUFFER>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_MAP_INPUT_RESOURCE>() == 1544);
    assert!(::core::mem::align_of::<NV_ENC_MAP_INPUT_RESOURCE>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_INPUT_RESOURCE_OPENGL_TEX>() == 8);
    assert!(::core::mem::align_of::<NV_ENC_INPUT_RESOURCE_OPENGL_TEX>() == 4);
    assert!(::core::mem::size_of::<NV_ENC_FENCE_POINT_D3D12>() == 64);
    assert!(::core::mem::align_of::<NV_ENC_FENCE_POINT_D3D12>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_INPUT_RESOURCE_D3D12>() == 272);
    assert!(::core::mem::align_of::<NV_ENC_INPUT_RESOURCE_D3D12>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_OUTPUT_RESOURCE_D3D12>() == 272);
    assert!(::core::mem::align_of::<NV_ENC_OUTPUT_RESOURCE_D3D12>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_REGISTER_RESOURCE>() == 1536);
    assert!(::core::mem::align_of::<NV_ENC_REGISTER_RESOURCE>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_STAT>() == 1544);
    assert!(::core::mem::align_of::<NV_ENC_STAT>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_SEQUENCE_PARAM_PAYLOAD>() == 1544);
    assert!(::core::mem::align_of::<NV_ENC_SEQUENCE_PARAM_PAYLOAD>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_EVENT_PARAMS>() == 1544);
    assert!(::core::mem::align_of::<NV_ENC_EVENT_PARAMS>() == 8);
    assert!(::core::mem::size_of::<NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS>() == 1552);
    assert!(::core::mem::align_of::<NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS>() == 8);
    assert!(::core::mem::size_of::<NV_ENCODE_API_FUNCTION_LIST>() == 2552);
    assert!(::core::mem::align_of::<NV_ENCODE_API_FUNCTION_LIST>() == 8);
    assert!(::core::mem::offset_of!(GUID, Data1) == 0);
    assert!(::core::mem::offset_of!(GUID, Data2) == 4);
    assert!(::core::mem::offset_of!(GUID, Data3) == 6);
    assert!(::core::mem::offset_of!(GUID, Data4) == 8);
    assert!(::core::mem::offset_of!(NVENC_RECT, left) == 0);
    assert!(::core::mem::offset_of!(NVENC_RECT, top) == 4);
    assert!(::core::mem::offset_of!(NVENC_RECT, right) == 8);
    assert!(::core::mem::offset_of!(NVENC_RECT, bottom) == 12);
    assert!(::core::mem::offset_of!(NV_ENC_CAPS_PARAM, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_CAPS_PARAM, capsToQuery) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_CAPS_PARAM, reserved) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_RESTORE_ENCODER_STATE_PARAMS, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_RESTORE_ENCODER_STATE_PARAMS, bufferIdx) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_RESTORE_ENCODER_STATE_PARAMS, state) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_RESTORE_ENCODER_STATE_PARAMS, reserved) == 12);
    assert!(::core::mem::offset_of!(NV_ENC_RESTORE_ENCODER_STATE_PARAMS, outputBitstream) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_RESTORE_ENCODER_STATE_PARAMS, completionEvent) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_RESTORE_ENCODER_STATE_PARAMS, reserved1) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_RESTORE_ENCODER_STATE_PARAMS, reserved2) == 288);
    assert!(::core::mem::offset_of!(NV_ENC_OUTPUT_STATS_BLOCK, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_OUTPUT_STATS_BLOCK, QP) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_OUTPUT_STATS_BLOCK, reserved) == 5);
    assert!(::core::mem::offset_of!(NV_ENC_OUTPUT_STATS_BLOCK, bitcount) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_OUTPUT_STATS_BLOCK, satdCost) == 12);
    assert!(::core::mem::offset_of!(NV_ENC_OUTPUT_STATS_BLOCK, reserved1) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_OUTPUT_STATS_ROW, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_OUTPUT_STATS_ROW, QP) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_OUTPUT_STATS_ROW, reserved) == 5);
    assert!(::core::mem::offset_of!(NV_ENC_OUTPUT_STATS_ROW, bitcount) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_OUTPUT_STATS_ROW, satdCost) == 12);
    assert!(::core::mem::offset_of!(NV_ENC_OUTPUT_STATS_ROW, reserved1) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_ENCODE_OUT_PARAMS, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_ENCODE_OUT_PARAMS, bitstreamSizeInBytes) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_ENCODE_OUT_PARAMS, reserved) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_LOOKAHEAD_PIC_PARAMS, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_LOOKAHEAD_PIC_PARAMS, reserved) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_LOOKAHEAD_PIC_PARAMS, inputBuffer) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_LOOKAHEAD_PIC_PARAMS, pictureType) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_LOOKAHEAD_PIC_PARAMS, bufferFmt) == 20);
    assert!(::core::mem::offset_of!(NV_ENC_LOOKAHEAD_PIC_PARAMS, encodePicFlags) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_LOOKAHEAD_PIC_PARAMS, reserved1) == 28);
    assert!(::core::mem::offset_of!(NV_ENC_LOOKAHEAD_PIC_PARAMS, reserved2) == 272);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_INPUT_BUFFER, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_INPUT_BUFFER, width) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_INPUT_BUFFER, height) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_INPUT_BUFFER, memoryHeap) == 12);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_INPUT_BUFFER, bufferFmt) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_INPUT_BUFFER, reserved) == 20);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_INPUT_BUFFER, inputBuffer) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_INPUT_BUFFER, pSysMemBuffer) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_INPUT_BUFFER, reserved1) == 40);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_INPUT_BUFFER, reserved2) == 272);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_BITSTREAM_BUFFER, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_BITSTREAM_BUFFER, size) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_BITSTREAM_BUFFER, memoryHeap) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_BITSTREAM_BUFFER, reserved) == 12);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_BITSTREAM_BUFFER, bitstreamBuffer) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_BITSTREAM_BUFFER, bitstreamBufferPtr) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_BITSTREAM_BUFFER, reserved1) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_BITSTREAM_BUFFER, reserved2) == 264);
    assert!(::core::mem::offset_of!(NV_ENC_MVECTOR, mvx) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_MVECTOR, mvy) == 2);
    assert!(::core::mem::offset_of!(NV_ENC_H264_MV_DATA, mv) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_H264_MV_DATA, mbType) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_H264_MV_DATA, partitionType) == 17);
    assert!(::core::mem::offset_of!(NV_ENC_H264_MV_DATA, reserved) == 18);
    assert!(::core::mem::offset_of!(NV_ENC_H264_MV_DATA, mbCost) == 20);
    assert!(::core::mem::offset_of!(NV_ENC_HEVC_MV_DATA, mv) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_HEVC_MV_DATA, cuType) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_HEVC_MV_DATA, cuSize) == 17);
    assert!(::core::mem::offset_of!(NV_ENC_HEVC_MV_DATA, partitionMode) == 18);
    assert!(::core::mem::offset_of!(NV_ENC_HEVC_MV_DATA, lastCUInCTB) == 19);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_MV_BUFFER, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_MV_BUFFER, reserved) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_MV_BUFFER, mvBuffer) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_MV_BUFFER, reserved1) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_CREATE_MV_BUFFER, reserved2) == 1032);
    assert!(::core::mem::offset_of!(NV_ENC_QP, qpInterP) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_QP, qpInterB) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_QP, qpIntra) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, rateControlMode) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, constQP) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, averageBitRate) == 20);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, maxBitRate) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, vbvBufferSize) == 28);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, vbvInitialDelay) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, minQP) == 40);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, maxQP) == 52);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, initialRCQP) == 64);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, temporallayerIdxMask) == 76);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, temporalLayerQP) == 80);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, targetQuality) == 88);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, targetQualityLSB) == 89);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, lookaheadDepth) == 90);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, lowDelayKeyFrameScale) == 92);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, yDcQPIndexOffset) == 93);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, uDcQPIndexOffset) == 94);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, vDcQPIndexOffset) == 95);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, qpMapMode) == 96);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, multiPass) == 100);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, alphaLayerBitrateRatio) == 104);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, cbQPIndexOffset) == 108);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, crQPIndexOffset) == 109);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, reserved2) == 110);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, lookaheadLevel) == 112);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, viewBitrateRatios) == 116);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, reserved3) == 123);
    assert!(::core::mem::offset_of!(NV_ENC_RC_PARAMS, reserved1) == 124);
    assert!(::core::mem::offset_of!(NV_ENC_CLOCK_TIMESTAMP_SET, timeOffset) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_TIME_CODE, displayPicStruct) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_TIME_CODE, clockTimestamp) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_TIME_CODE, skipClockTimestampInsertion) == 28);
    assert!(::core::mem::offset_of!(HEVC_3D_REFERENCE_DISPLAY_INFO, precRefDisplayWidth) == 4);
    assert!(::core::mem::offset_of!(HEVC_3D_REFERENCE_DISPLAY_INFO, precRefViewingDist) == 8);
    assert!(::core::mem::offset_of!(HEVC_3D_REFERENCE_DISPLAY_INFO, numRefDisplaysMinus1) == 12);
    assert!(::core::mem::offset_of!(HEVC_3D_REFERENCE_DISPLAY_INFO, leftViewId) == 16);
    assert!(::core::mem::offset_of!(HEVC_3D_REFERENCE_DISPLAY_INFO, rightViewId) == 144);
    assert!(::core::mem::offset_of!(HEVC_3D_REFERENCE_DISPLAY_INFO, exponentRefDisplayWidth) == 272);
    assert!(::core::mem::offset_of!(HEVC_3D_REFERENCE_DISPLAY_INFO, mantissaRefDisplayWidth) == 400);
    assert!(::core::mem::offset_of!(HEVC_3D_REFERENCE_DISPLAY_INFO, exponentRefViewingDistance) == 528);
    assert!(::core::mem::offset_of!(HEVC_3D_REFERENCE_DISPLAY_INFO, mantissaRefViewingDistance) == 656);
    assert!(::core::mem::offset_of!(HEVC_3D_REFERENCE_DISPLAY_INFO, numSampleShiftPlus512) == 784);
    assert!(::core::mem::offset_of!(HEVC_3D_REFERENCE_DISPLAY_INFO, additionalShiftPresentFlag) == 912);
    assert!(::core::mem::offset_of!(HEVC_3D_REFERENCE_DISPLAY_INFO, reserved2) == 944);
    assert!(::core::mem::offset_of!(CHROMA_POINTS, x) == 0);
    assert!(::core::mem::offset_of!(CHROMA_POINTS, y) == 2);
    assert!(::core::mem::offset_of!(MASTERING_DISPLAY_INFO, g) == 0);
    assert!(::core::mem::offset_of!(MASTERING_DISPLAY_INFO, b) == 4);
    assert!(::core::mem::offset_of!(MASTERING_DISPLAY_INFO, r) == 8);
    assert!(::core::mem::offset_of!(MASTERING_DISPLAY_INFO, whitePoint) == 12);
    assert!(::core::mem::offset_of!(MASTERING_DISPLAY_INFO, maxLuma) == 16);
    assert!(::core::mem::offset_of!(MASTERING_DISPLAY_INFO, minLuma) == 20);
    assert!(::core::mem::offset_of!(CONTENT_LIGHT_LEVEL, maxContentLightLevel) == 0);
    assert!(::core::mem::offset_of!(CONTENT_LIGHT_LEVEL, maxPicAverageLightLevel) == 2);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_VUI_PARAMETERS, overscanInfoPresentFlag) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_VUI_PARAMETERS, overscanInfo) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_VUI_PARAMETERS, videoSignalTypePresentFlag) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_VUI_PARAMETERS, videoFormat) == 12);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_VUI_PARAMETERS, videoFullRangeFlag) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_VUI_PARAMETERS, colourDescriptionPresentFlag) == 20);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_VUI_PARAMETERS, colourPrimaries) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_VUI_PARAMETERS, transferCharacteristics) == 28);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_VUI_PARAMETERS, colourMatrix) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_VUI_PARAMETERS, chromaSampleLocationFlag) == 36);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_VUI_PARAMETERS, chromaSampleLocationTop) == 40);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_VUI_PARAMETERS, chromaSampleLocationBot) == 44);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_VUI_PARAMETERS, bitstreamRestrictionFlag) == 48);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_VUI_PARAMETERS, timingInfoPresentFlag) == 52);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_VUI_PARAMETERS, numUnitInTicks) == 56);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_VUI_PARAMETERS, timeScale) == 60);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_VUI_PARAMETERS, reserved) == 64);
    assert!(::core::mem::offset_of!(NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE, reserved1) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, level) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, idrPeriod) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, separateColourPlaneFlag) == 12);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, disableDeblockingFilterIDC) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, numTemporalLayers) == 20);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, spsId) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, ppsId) == 28);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, adaptiveTransformMode) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, fmoMode) == 36);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, bdirectMode) == 40);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, entropyCodingMode) == 44);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, stereoMode) == 48);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, intraRefreshPeriod) == 52);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, intraRefreshCnt) == 56);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, maxNumRefFrames) == 60);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, sliceMode) == 64);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, sliceModeData) == 68);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, h264VUIParameters) == 72);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, ltrNumFrames) == 184);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, ltrTrustMode) == 188);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, chromaFormatIDC) == 192);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, maxTemporalLayers) == 196);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, useBFramesAsRef) == 200);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, numRefL0) == 204);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, numRefL1) == 208);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, outputBitDepth) == 212);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, inputBitDepth) == 216);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, tfLevel) == 220);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, reserved1) == 224);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264, reserved2) == 1280);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, level) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, tier) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, minCUSize) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, maxCUSize) == 12);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, idrPeriod) == 20);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, intraRefreshPeriod) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, intraRefreshCnt) == 28);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, maxNumRefFramesInDPB) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, ltrNumFrames) == 36);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, vpsId) == 40);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, spsId) == 44);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, ppsId) == 48);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, sliceMode) == 52);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, sliceModeData) == 56);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, maxTemporalLayersMinus1) == 60);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, hevcVUIParameters) == 64);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, ltrTrustMode) == 176);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, useBFramesAsRef) == 180);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, numRefL0) == 184);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, numRefL1) == 188);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, tfLevel) == 192);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, disableDeblockingFilterIDC) == 196);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, outputBitDepth) == 200);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, inputBitDepth) == 204);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, numTemporalLayers) == 208);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, numViews) == 212);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, reserved1) == 216);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC, reserved2) == 1048);
    assert!(::core::mem::offset_of!(NV_ENC_FILM_GRAIN_PARAMS_AV1, pointYValue) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_FILM_GRAIN_PARAMS_AV1, pointYScaling) == 18);
    assert!(::core::mem::offset_of!(NV_ENC_FILM_GRAIN_PARAMS_AV1, pointCbValue) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_FILM_GRAIN_PARAMS_AV1, pointCbScaling) == 42);
    assert!(::core::mem::offset_of!(NV_ENC_FILM_GRAIN_PARAMS_AV1, pointCrValue) == 52);
    assert!(::core::mem::offset_of!(NV_ENC_FILM_GRAIN_PARAMS_AV1, pointCrScaling) == 62);
    assert!(::core::mem::offset_of!(NV_ENC_FILM_GRAIN_PARAMS_AV1, arCoeffsYPlus128) == 72);
    assert!(::core::mem::offset_of!(NV_ENC_FILM_GRAIN_PARAMS_AV1, arCoeffsCbPlus128) == 96);
    assert!(::core::mem::offset_of!(NV_ENC_FILM_GRAIN_PARAMS_AV1, arCoeffsCrPlus128) == 121);
    assert!(::core::mem::offset_of!(NV_ENC_FILM_GRAIN_PARAMS_AV1, reserved2) == 146);
    assert!(::core::mem::offset_of!(NV_ENC_FILM_GRAIN_PARAMS_AV1, cbMult) == 148);
    assert!(::core::mem::offset_of!(NV_ENC_FILM_GRAIN_PARAMS_AV1, cbLumaMult) == 149);
    assert!(::core::mem::offset_of!(NV_ENC_FILM_GRAIN_PARAMS_AV1, cbOffset) == 150);
    assert!(::core::mem::offset_of!(NV_ENC_FILM_GRAIN_PARAMS_AV1, crMult) == 152);
    assert!(::core::mem::offset_of!(NV_ENC_FILM_GRAIN_PARAMS_AV1, crLumaMult) == 153);
    assert!(::core::mem::offset_of!(NV_ENC_FILM_GRAIN_PARAMS_AV1, crOffset) == 154);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, level) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, tier) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, minPartSize) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, maxPartSize) == 12);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, idrPeriod) == 20);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, intraRefreshPeriod) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, intraRefreshCnt) == 28);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, maxNumRefFramesInDPB) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, numTileColumns) == 36);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, numTileRows) == 40);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, reserved2) == 44);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, tileWidths) == 48);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, tileHeights) == 56);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, maxTemporalLayersMinus1) == 64);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, colorPrimaries) == 68);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, transferCharacteristics) == 72);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, matrixCoefficients) == 76);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, colorRange) == 80);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, chromaSamplePosition) == 84);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, useBFramesAsRef) == 88);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, filmGrainParams) == 96);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, numFwdRefs) == 104);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, numBwdRefs) == 108);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, outputBitDepth) == 112);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, inputBitDepth) == 116);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, ltrNumFrames) == 120);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, numTemporalLayers) == 124);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, tfLevel) == 128);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, reserved1) == 132);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_AV1, reserved3) == 1056);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_MEONLY, reserved1) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_H264_MEONLY, reserved2) == 1024);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC_MEONLY, reserved) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG_HEVC_MEONLY, reserved1) == 1024);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG, profileGUID) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG, gopLength) == 20);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG, frameIntervalP) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG, monoChromeEncoding) == 28);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG, frameFieldMode) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG, mvPrecision) == 36);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG, rcParams) == 40);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG, encodeCodecConfig) == 168);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG, reserved) == 1960);
    assert!(::core::mem::offset_of!(NV_ENC_CONFIG, reserved2) == 3072);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, encodeGUID) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, presetGUID) == 20);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, encodeWidth) == 36);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, encodeHeight) == 40);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, darWidth) == 44);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, darHeight) == 48);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, frameRateNum) == 52);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, frameRateDen) == 56);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, enableEncodeAsync) == 60);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, enablePTD) == 64);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, privDataSize) == 72);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, reserved) == 76);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, privData) == 80);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, encodeConfig) == 88);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, maxEncodeWidth) == 96);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, maxEncodeHeight) == 100);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, maxMEHintCountsPerBlock) == 104);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, tuningInfo) == 136);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, bufferFormat) == 140);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, numStateBuffers) == 144);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, outputStatsLevel) == 148);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, reserved1) == 152);
    assert!(::core::mem::offset_of!(NV_ENC_INITIALIZE_PARAMS, reserved2) == 1288);
    assert!(::core::mem::offset_of!(NV_ENC_RECONFIGURE_PARAMS, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_RECONFIGURE_PARAMS, reserved) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_RECONFIGURE_PARAMS, reInitEncodeParams) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_RECONFIGURE_PARAMS, reserved2) == 1812);
    assert!(::core::mem::offset_of!(NV_ENC_PRESET_CONFIG, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_PRESET_CONFIG, reserved) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_PRESET_CONFIG, presetCfg) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_PRESET_CONFIG, reserved1) == 3592);
    assert!(::core::mem::offset_of!(NV_ENC_PRESET_CONFIG, reserved2) == 4616);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_MVC, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_MVC, viewID) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_MVC, temporalID) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_MVC, priorityID) == 12);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_MVC, reserved1) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_MVC, reserved2) == 64);
    assert!(::core::mem::offset_of!(NV_ENC_SEI_PAYLOAD, payloadSize) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_SEI_PAYLOAD, payloadType) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_SEI_PAYLOAD, payload) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, displayPOCSyntax) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, reserved3) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, refPicFlag) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, colourPlaneId) == 12);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, forceIntraRefreshWithFrameCnt) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, sliceTypeData) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, sliceTypeArrayCnt) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, seiPayloadArrayCnt) == 36);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, seiPayloadArray) == 40);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, sliceMode) == 48);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, sliceModeData) == 52);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, ltrMarkFrameIdx) == 56);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, ltrUseFrameBitmap) == 60);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, ltrUsageMode) == 64);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, forceIntraSliceCount) == 68);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, forceIntraSliceIdx) == 72);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, h264ExtPicParams) == 80);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, timeCode) == 208);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, reserved) == 240);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_H264, reserved2) == 1048);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, displayPOCSyntax) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, refPicFlag) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, temporalId) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, forceIntraRefreshWithFrameCnt) == 12);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, reserved1) == 20);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, sliceTypeData) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, sliceTypeArrayCnt) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, sliceMode) == 36);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, sliceModeData) == 40);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, ltrMarkFrameIdx) == 44);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, ltrUseFrameBitmap) == 48);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, ltrUsageMode) == 52);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, seiPayloadArrayCnt) == 56);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, reserved) == 60);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, seiPayloadArray) == 64);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, timeCode) == 72);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, numTemporalLayers) == 104);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, viewId) == 108);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, p3DReferenceDisplayInfo) == 112);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, pMaxCll) == 120);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, pMasteringDisplay) == 128);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, reserved2) == 136);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_HEVC, reserved3) == 1072);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, displayPOCSyntax) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, refPicFlag) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, temporalId) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, forceIntraRefreshWithFrameCnt) == 12);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, numTileColumns) == 20);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, numTileRows) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, reserved) == 28);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, tileWidths) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, tileHeights) == 40);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, obuPayloadArrayCnt) == 48);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, reserved1) == 52);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, obuPayloadArray) == 56);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, filmGrainParams) == 64);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, ltrMarkFrameIdx) == 72);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, ltrUseFrameBitmap) == 76);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, numTemporalLayers) == 80);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, reserved4) == 84);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, pMaxCll) == 88);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, pMasteringDisplay) == 96);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, reserved2) == 104);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS_AV1, reserved3) == 1072);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, inputWidth) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, inputHeight) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, inputPitch) == 12);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, encodePicFlags) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, frameIdx) == 20);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, inputTimeStamp) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, inputDuration) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, inputBuffer) == 40);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, outputBitstream) == 48);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, completionEvent) == 56);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, bufferFmt) == 64);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, pictureStruct) == 68);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, pictureType) == 72);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, codecPicParams) == 80);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, meHintCountsPerBlock) == 1624);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, meExternalHints) == 1656);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, reserved2) == 1664);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, reserved5) == 1696);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, qpDeltaMap) == 1712);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, qpDeltaMapSize) == 1720);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, reservedBitFields) == 1724);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, meHintRefPicDist) == 1728);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, diffPicNumHint) == 1732);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, alphaBuffer) == 1736);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, meExternalSbHints) == 1744);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, meSbHintsCount) == 1752);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, stateBufferIdx) == 1756);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, outputReconBuffer) == 1760);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, reserved3) == 1768);
    assert!(::core::mem::offset_of!(NV_ENC_PIC_PARAMS, reserved6) == 2904);
    assert!(::core::mem::offset_of!(NV_ENC_MEONLY_PARAMS, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_MEONLY_PARAMS, inputWidth) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_MEONLY_PARAMS, inputHeight) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_MEONLY_PARAMS, reserved) == 12);
    assert!(::core::mem::offset_of!(NV_ENC_MEONLY_PARAMS, inputBuffer) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_MEONLY_PARAMS, referenceFrame) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_MEONLY_PARAMS, mvBuffer) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_MEONLY_PARAMS, reserved2) == 40);
    assert!(::core::mem::offset_of!(NV_ENC_MEONLY_PARAMS, bufferFmt) == 44);
    assert!(::core::mem::offset_of!(NV_ENC_MEONLY_PARAMS, completionEvent) == 48);
    assert!(::core::mem::offset_of!(NV_ENC_MEONLY_PARAMS, viewID) == 56);
    assert!(::core::mem::offset_of!(NV_ENC_MEONLY_PARAMS, meHintCountsPerBlock) == 60);
    assert!(::core::mem::offset_of!(NV_ENC_MEONLY_PARAMS, meExternalHints) == 96);
    assert!(::core::mem::offset_of!(NV_ENC_MEONLY_PARAMS, reserved1) == 104);
    assert!(::core::mem::offset_of!(NV_ENC_MEONLY_PARAMS, reserved3) == 1072);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, outputBitstream) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, sliceOffsets) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, frameIdx) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, hwEncodeStatus) == 28);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, numSlices) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, bitstreamSizeInBytes) == 36);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, outputTimeStamp) == 40);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, outputDuration) == 48);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, bitstreamBufferPtr) == 56);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, pictureType) == 64);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, pictureStruct) == 68);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, frameAvgQP) == 72);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, frameSatd) == 76);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, ltrFrameIdx) == 80);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, ltrFrameBitmap) == 84);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, temporalId) == 88);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, intraMBCount) == 92);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, interMBCount) == 96);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, averageMVX) == 100);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, averageMVY) == 104);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, alphaLayerSizeInBytes) == 108);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, outputStatsPtrSize) == 112);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, reserved) == 116);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, outputStatsPtr) == 120);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, frameIdxDisplay) == 128);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, reserved1) == 132);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, reserved2) == 1008);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_BITSTREAM, reservedInternal) == 1512);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_INPUT_BUFFER, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_INPUT_BUFFER, inputBuffer) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_INPUT_BUFFER, bufferDataPtr) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_INPUT_BUFFER, pitch) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_INPUT_BUFFER, reserved1) == 28);
    assert!(::core::mem::offset_of!(NV_ENC_LOCK_INPUT_BUFFER, reserved2) == 1032);
    assert!(::core::mem::offset_of!(NV_ENC_MAP_INPUT_RESOURCE, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_MAP_INPUT_RESOURCE, subResourceIndex) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_MAP_INPUT_RESOURCE, inputResource) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_MAP_INPUT_RESOURCE, registeredResource) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_MAP_INPUT_RESOURCE, mappedResource) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_MAP_INPUT_RESOURCE, mappedBufferFmt) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_MAP_INPUT_RESOURCE, reserved1) == 36);
    assert!(::core::mem::offset_of!(NV_ENC_MAP_INPUT_RESOURCE, reserved2) == 1040);
    assert!(::core::mem::offset_of!(NV_ENC_INPUT_RESOURCE_OPENGL_TEX, texture) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_INPUT_RESOURCE_OPENGL_TEX, target) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_FENCE_POINT_D3D12, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_FENCE_POINT_D3D12, reserved) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_FENCE_POINT_D3D12, pFence) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_FENCE_POINT_D3D12, waitValue) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_FENCE_POINT_D3D12, signalValue) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_FENCE_POINT_D3D12, reserved1) == 36);
    assert!(::core::mem::offset_of!(NV_ENC_INPUT_RESOURCE_D3D12, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_INPUT_RESOURCE_D3D12, reserved) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_INPUT_RESOURCE_D3D12, pInputBuffer) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_INPUT_RESOURCE_D3D12, inputFencePoint) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_INPUT_RESOURCE_D3D12, reserved1) == 80);
    assert!(::core::mem::offset_of!(NV_ENC_INPUT_RESOURCE_D3D12, reserved2) == 144);
    assert!(::core::mem::offset_of!(NV_ENC_OUTPUT_RESOURCE_D3D12, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_OUTPUT_RESOURCE_D3D12, reserved) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_OUTPUT_RESOURCE_D3D12, pOutputBuffer) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_OUTPUT_RESOURCE_D3D12, outputFencePoint) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_OUTPUT_RESOURCE_D3D12, reserved1) == 80);
    assert!(::core::mem::offset_of!(NV_ENC_OUTPUT_RESOURCE_D3D12, reserved2) == 144);
    assert!(::core::mem::offset_of!(NV_ENC_REGISTER_RESOURCE, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_REGISTER_RESOURCE, resourceType) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_REGISTER_RESOURCE, width) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_REGISTER_RESOURCE, height) == 12);
    assert!(::core::mem::offset_of!(NV_ENC_REGISTER_RESOURCE, pitch) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_REGISTER_RESOURCE, subResourceIndex) == 20);
    assert!(::core::mem::offset_of!(NV_ENC_REGISTER_RESOURCE, resourceToRegister) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_REGISTER_RESOURCE, registeredResource) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_REGISTER_RESOURCE, bufferFormat) == 40);
    assert!(::core::mem::offset_of!(NV_ENC_REGISTER_RESOURCE, bufferUsage) == 44);
    assert!(::core::mem::offset_of!(NV_ENC_REGISTER_RESOURCE, pInputFencePoint) == 48);
    assert!(::core::mem::offset_of!(NV_ENC_REGISTER_RESOURCE, chromaOffset) == 56);
    assert!(::core::mem::offset_of!(NV_ENC_REGISTER_RESOURCE, chromaOffsetIn) == 64);
    assert!(::core::mem::offset_of!(NV_ENC_REGISTER_RESOURCE, reserved1) == 72);
    assert!(::core::mem::offset_of!(NV_ENC_REGISTER_RESOURCE, reserved2) == 1048);
    assert!(::core::mem::offset_of!(NV_ENC_STAT, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_STAT, reserved) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_STAT, outputBitStream) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_STAT, bitStreamSize) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_STAT, picType) == 20);
    assert!(::core::mem::offset_of!(NV_ENC_STAT, lastValidByteOffset) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_STAT, sliceOffsets) == 28);
    assert!(::core::mem::offset_of!(NV_ENC_STAT, picIdx) == 92);
    assert!(::core::mem::offset_of!(NV_ENC_STAT, frameAvgQP) == 96);
    assert!(::core::mem::offset_of!(NV_ENC_STAT, ltrFrameIdx) == 104);
    assert!(::core::mem::offset_of!(NV_ENC_STAT, intraMBCount) == 108);
    assert!(::core::mem::offset_of!(NV_ENC_STAT, interMBCount) == 112);
    assert!(::core::mem::offset_of!(NV_ENC_STAT, averageMVX) == 116);
    assert!(::core::mem::offset_of!(NV_ENC_STAT, averageMVY) == 120);
    assert!(::core::mem::offset_of!(NV_ENC_STAT, reserved1) == 124);
    assert!(::core::mem::offset_of!(NV_ENC_STAT, reserved2) == 1032);
    assert!(::core::mem::offset_of!(NV_ENC_SEQUENCE_PARAM_PAYLOAD, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_SEQUENCE_PARAM_PAYLOAD, inBufferSize) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_SEQUENCE_PARAM_PAYLOAD, spsId) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_SEQUENCE_PARAM_PAYLOAD, ppsId) == 12);
    assert!(::core::mem::offset_of!(NV_ENC_SEQUENCE_PARAM_PAYLOAD, spsppsBuffer) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_SEQUENCE_PARAM_PAYLOAD, outSPSPPSPayloadSize) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_SEQUENCE_PARAM_PAYLOAD, reserved) == 32);
    assert!(::core::mem::offset_of!(NV_ENC_SEQUENCE_PARAM_PAYLOAD, reserved2) == 1032);
    assert!(::core::mem::offset_of!(NV_ENC_EVENT_PARAMS, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_EVENT_PARAMS, reserved) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_EVENT_PARAMS, completionEvent) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_EVENT_PARAMS, reserved1) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_EVENT_PARAMS, reserved2) == 1032);
    assert!(::core::mem::offset_of!(NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS, deviceType) == 4);
    assert!(::core::mem::offset_of!(NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS, device) == 8);
    assert!(::core::mem::offset_of!(NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS, reserved) == 16);
    assert!(::core::mem::offset_of!(NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS, apiVersion) == 24);
    assert!(::core::mem::offset_of!(NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS, reserved1) == 28);
    assert!(::core::mem::offset_of!(NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS, reserved2) == 1040);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, version) == 0);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, reserved) == 4);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncOpenEncodeSession) == 8);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncGetEncodeGUIDCount) == 16);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncGetEncodeProfileGUIDCount) == 24);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncGetEncodeProfileGUIDs) == 32);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncGetEncodeGUIDs) == 40);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncGetInputFormatCount) == 48);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncGetInputFormats) == 56);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncGetEncodeCaps) == 64);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncGetEncodePresetCount) == 72);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncGetEncodePresetGUIDs) == 80);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncGetEncodePresetConfig) == 88);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncInitializeEncoder) == 96);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncCreateInputBuffer) == 104);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncDestroyInputBuffer) == 112);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncCreateBitstreamBuffer) == 120);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncDestroyBitstreamBuffer) == 128);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncEncodePicture) == 136);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncLockBitstream) == 144);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncUnlockBitstream) == 152);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncLockInputBuffer) == 160);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncUnlockInputBuffer) == 168);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncGetEncodeStats) == 176);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncGetSequenceParams) == 184);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncRegisterAsyncEvent) == 192);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncUnregisterAsyncEvent) == 200);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncMapInputResource) == 208);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncUnmapInputResource) == 216);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncDestroyEncoder) == 224);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncInvalidateRefFrames) == 232);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncOpenEncodeSessionEx) == 240);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncRegisterResource) == 248);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncUnregisterResource) == 256);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncReconfigureEncoder) == 264);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, reserved1) == 272);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncCreateMVBuffer) == 280);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncDestroyMVBuffer) == 288);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncRunMotionEstimationOnly) == 296);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncGetLastErrorString) == 304);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncSetIOCudaStreams) == 312);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncGetEncodePresetConfigEx) == 320);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncGetSequenceParamEx) == 328);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncRestoreEncoderState) == 336);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, nvEncLookaheadPicture) == 344);
    assert!(::core::mem::offset_of!(NV_ENCODE_API_FUNCTION_LIST, reserved2) == 352);
};

#[cfg(test)]
mod bitfieldLayout {
    use super::*;
    fn bits<T>(v: &T) -> (i32, i32) { let p = unsafe { ::core::slice::from_raw_parts(v as *const T as *const u8, ::core::mem::size_of::<T>()) }; let mut first = -1; let mut count = 0; for i in 0..p.len() * 8 { if p[i / 8] & (1 << (i % 8)) != 0 { if first < 0 { first = i as i32; } count += 1; } } (first, count) }
    #[test]
    fn matchesMsvc() {
        { let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableMinQP(1); let a = bits(&s).0; let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableMinQP(!0); assert_eq!((a, bits(&s).1), (288, 1), "NV_ENC_RC_PARAMS.enableMinQP"); }
        { let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableMaxQP(1); let a = bits(&s).0; let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableMaxQP(!0); assert_eq!((a, bits(&s).1), (289, 1), "NV_ENC_RC_PARAMS.enableMaxQP"); }
        { let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableInitialRCQP(1); let a = bits(&s).0; let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableInitialRCQP(!0); assert_eq!((a, bits(&s).1), (290, 1), "NV_ENC_RC_PARAMS.enableInitialRCQP"); }
        { let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableAQ(1); let a = bits(&s).0; let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableAQ(!0); assert_eq!((a, bits(&s).1), (291, 1), "NV_ENC_RC_PARAMS.enableAQ"); }
        { let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_reservedBitField1(1); let a = bits(&s).0; let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_reservedBitField1(!0); assert_eq!((a, bits(&s).1), (292, 1), "NV_ENC_RC_PARAMS.reservedBitField1"); }
        { let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableLookahead(1); let a = bits(&s).0; let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableLookahead(!0); assert_eq!((a, bits(&s).1), (293, 1), "NV_ENC_RC_PARAMS.enableLookahead"); }
        { let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_disableIadapt(1); let a = bits(&s).0; let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_disableIadapt(!0); assert_eq!((a, bits(&s).1), (294, 1), "NV_ENC_RC_PARAMS.disableIadapt"); }
        { let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_disableBadapt(1); let a = bits(&s).0; let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_disableBadapt(!0); assert_eq!((a, bits(&s).1), (295, 1), "NV_ENC_RC_PARAMS.disableBadapt"); }
        { let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableTemporalAQ(1); let a = bits(&s).0; let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableTemporalAQ(!0); assert_eq!((a, bits(&s).1), (296, 1), "NV_ENC_RC_PARAMS.enableTemporalAQ"); }
        { let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_zeroReorderDelay(1); let a = bits(&s).0; let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_zeroReorderDelay(!0); assert_eq!((a, bits(&s).1), (297, 1), "NV_ENC_RC_PARAMS.zeroReorderDelay"); }
        { let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableNonRefP(1); let a = bits(&s).0; let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableNonRefP(!0); assert_eq!((a, bits(&s).1), (298, 1), "NV_ENC_RC_PARAMS.enableNonRefP"); }
        { let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_strictGOPTarget(1); let a = bits(&s).0; let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_strictGOPTarget(!0); assert_eq!((a, bits(&s).1), (299, 1), "NV_ENC_RC_PARAMS.strictGOPTarget"); }
        { let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_aqStrength(1); let a = bits(&s).0; let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_aqStrength(!0); assert_eq!((a, bits(&s).1), (300, 4), "NV_ENC_RC_PARAMS.aqStrength"); }
        { let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableExtLookahead(1); let a = bits(&s).0; let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableExtLookahead(!0); assert_eq!((a, bits(&s).1), (304, 1), "NV_ENC_RC_PARAMS.enableExtLookahead"); }
        { let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_reservedBitFields(1); let a = bits(&s).0; let mut s: NV_ENC_RC_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_reservedBitFields(!0); assert_eq!((a, bits(&s).1), (305, 15), "NV_ENC_RC_PARAMS.reservedBitFields"); }
        { let mut s: NV_ENC_CLOCK_TIMESTAMP_SET = unsafe { ::core::mem::zeroed() }; s.set_countingTypeLSB(1); let a = bits(&s).0; let mut s: NV_ENC_CLOCK_TIMESTAMP_SET = unsafe { ::core::mem::zeroed() }; s.set_countingTypeLSB(!0); assert_eq!((a, bits(&s).1), (0, 1), "NV_ENC_CLOCK_TIMESTAMP_SET.countingTypeLSB"); }
        { let mut s: NV_ENC_CLOCK_TIMESTAMP_SET = unsafe { ::core::mem::zeroed() }; s.set_discontinuityFlag(1); let a = bits(&s).0; let mut s: NV_ENC_CLOCK_TIMESTAMP_SET = unsafe { ::core::mem::zeroed() }; s.set_discontinuityFlag(!0); assert_eq!((a, bits(&s).1), (1, 1), "NV_ENC_CLOCK_TIMESTAMP_SET.discontinuityFlag"); }
        { let mut s: NV_ENC_CLOCK_TIMESTAMP_SET = unsafe { ::core::mem::zeroed() }; s.set_cntDroppedFrames(1); let a = bits(&s).0; let mut s: NV_ENC_CLOCK_TIMESTAMP_SET = unsafe { ::core::mem::zeroed() }; s.set_cntDroppedFrames(!0); assert_eq!((a, bits(&s).1), (2, 1), "NV_ENC_CLOCK_TIMESTAMP_SET.cntDroppedFrames"); }
        { let mut s: NV_ENC_CLOCK_TIMESTAMP_SET = unsafe { ::core::mem::zeroed() }; s.set_nFrames(1); let a = bits(&s).0; let mut s: NV_ENC_CLOCK_TIMESTAMP_SET = unsafe { ::core::mem::zeroed() }; s.set_nFrames(!0); assert_eq!((a, bits(&s).1), (3, 8), "NV_ENC_CLOCK_TIMESTAMP_SET.nFrames"); }
        { let mut s: NV_ENC_CLOCK_TIMESTAMP_SET = unsafe { ::core::mem::zeroed() }; s.set_secondsValue(1); let a = bits(&s).0; let mut s: NV_ENC_CLOCK_TIMESTAMP_SET = unsafe { ::core::mem::zeroed() }; s.set_secondsValue(!0); assert_eq!((a, bits(&s).1), (11, 6), "NV_ENC_CLOCK_TIMESTAMP_SET.secondsValue"); }
        { let mut s: NV_ENC_CLOCK_TIMESTAMP_SET = unsafe { ::core::mem::zeroed() }; s.set_minutesValue(1); let a = bits(&s).0; let mut s: NV_ENC_CLOCK_TIMESTAMP_SET = unsafe { ::core::mem::zeroed() }; s.set_minutesValue(!0); assert_eq!((a, bits(&s).1), (17, 6), "NV_ENC_CLOCK_TIMESTAMP_SET.minutesValue"); }
        { let mut s: NV_ENC_CLOCK_TIMESTAMP_SET = unsafe { ::core::mem::zeroed() }; s.set_hoursValue(1); let a = bits(&s).0; let mut s: NV_ENC_CLOCK_TIMESTAMP_SET = unsafe { ::core::mem::zeroed() }; s.set_hoursValue(!0); assert_eq!((a, bits(&s).1), (23, 5), "NV_ENC_CLOCK_TIMESTAMP_SET.hoursValue"); }
        { let mut s: NV_ENC_CLOCK_TIMESTAMP_SET = unsafe { ::core::mem::zeroed() }; s.set_countingTypeMSB(1); let a = bits(&s).0; let mut s: NV_ENC_CLOCK_TIMESTAMP_SET = unsafe { ::core::mem::zeroed() }; s.set_countingTypeMSB(!0); assert_eq!((a, bits(&s).1), (28, 4), "NV_ENC_CLOCK_TIMESTAMP_SET.countingTypeMSB"); }
        { let mut s: HEVC_3D_REFERENCE_DISPLAY_INFO = unsafe { ::core::mem::zeroed() }; s.set_refViewingDistanceFlag(1); let a = bits(&s).0; let mut s: HEVC_3D_REFERENCE_DISPLAY_INFO = unsafe { ::core::mem::zeroed() }; s.set_refViewingDistanceFlag(!0); assert_eq!((a, bits(&s).1), (0, 1), "HEVC_3D_REFERENCE_DISPLAY_INFO.refViewingDistanceFlag"); }
        { let mut s: HEVC_3D_REFERENCE_DISPLAY_INFO = unsafe { ::core::mem::zeroed() }; s.set_threeDimensionalReferenceDisplaysExtensionFlag(1); let a = bits(&s).0; let mut s: HEVC_3D_REFERENCE_DISPLAY_INFO = unsafe { ::core::mem::zeroed() }; s.set_threeDimensionalReferenceDisplaysExtensionFlag(!0); assert_eq!((a, bits(&s).1), (1, 1), "HEVC_3D_REFERENCE_DISPLAY_INFO.threeDimensionalReferenceDisplaysExtensionFlag"); }
        { let mut s: HEVC_3D_REFERENCE_DISPLAY_INFO = unsafe { ::core::mem::zeroed() }; s.set_reserved(1); let a = bits(&s).0; let mut s: HEVC_3D_REFERENCE_DISPLAY_INFO = unsafe { ::core::mem::zeroed() }; s.set_reserved(!0); assert_eq!((a, bits(&s).1), (2, 30), "HEVC_3D_REFERENCE_DISPLAY_INFO.reserved"); }
        { let mut s: NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE = unsafe { ::core::mem::zeroed() }; s.set_numCandsPerBlk16x16(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE = unsafe { ::core::mem::zeroed() }; s.set_numCandsPerBlk16x16(!0); assert_eq!((a, bits(&s).1), (0, 4), "NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE.numCandsPerBlk16x16"); }
        { let mut s: NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE = unsafe { ::core::mem::zeroed() }; s.set_numCandsPerBlk16x8(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE = unsafe { ::core::mem::zeroed() }; s.set_numCandsPerBlk16x8(!0); assert_eq!((a, bits(&s).1), (4, 4), "NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE.numCandsPerBlk16x8"); }
        { let mut s: NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE = unsafe { ::core::mem::zeroed() }; s.set_numCandsPerBlk8x16(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE = unsafe { ::core::mem::zeroed() }; s.set_numCandsPerBlk8x16(!0); assert_eq!((a, bits(&s).1), (8, 4), "NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE.numCandsPerBlk8x16"); }
        { let mut s: NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE = unsafe { ::core::mem::zeroed() }; s.set_numCandsPerBlk8x8(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE = unsafe { ::core::mem::zeroed() }; s.set_numCandsPerBlk8x8(!0); assert_eq!((a, bits(&s).1), (12, 4), "NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE.numCandsPerBlk8x8"); }
        { let mut s: NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE = unsafe { ::core::mem::zeroed() }; s.set_numCandsPerSb(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE = unsafe { ::core::mem::zeroed() }; s.set_numCandsPerSb(!0); assert_eq!((a, bits(&s).1), (16, 8), "NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE.numCandsPerSb"); }
        { let mut s: NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE = unsafe { ::core::mem::zeroed() }; s.set_reserved(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE = unsafe { ::core::mem::zeroed() }; s.set_reserved(!0); assert_eq!((a, bits(&s).1), (24, 8), "NVENC_EXTERNAL_ME_HINT_COUNTS_PER_BLOCKTYPE.reserved"); }
        { let mut s: NVENC_EXTERNAL_ME_HINT = unsafe { ::core::mem::zeroed() }; s.set_mvx(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_HINT = unsafe { ::core::mem::zeroed() }; s.set_mvx(!0); assert_eq!((a, bits(&s).1), (0, 12), "NVENC_EXTERNAL_ME_HINT.mvx"); }
        { let mut s: NVENC_EXTERNAL_ME_HINT = unsafe { ::core::mem::zeroed() }; s.set_mvy(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_HINT = unsafe { ::core::mem::zeroed() }; s.set_mvy(!0); assert_eq!((a, bits(&s).1), (12, 10), "NVENC_EXTERNAL_ME_HINT.mvy"); }
        { let mut s: NVENC_EXTERNAL_ME_HINT = unsafe { ::core::mem::zeroed() }; s.set_refidx(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_HINT = unsafe { ::core::mem::zeroed() }; s.set_refidx(!0); assert_eq!((a, bits(&s).1), (22, 5), "NVENC_EXTERNAL_ME_HINT.refidx"); }
        { let mut s: NVENC_EXTERNAL_ME_HINT = unsafe { ::core::mem::zeroed() }; s.set_dir(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_HINT = unsafe { ::core::mem::zeroed() }; s.set_dir(!0); assert_eq!((a, bits(&s).1), (27, 1), "NVENC_EXTERNAL_ME_HINT.dir"); }
        { let mut s: NVENC_EXTERNAL_ME_HINT = unsafe { ::core::mem::zeroed() }; s.set_partType(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_HINT = unsafe { ::core::mem::zeroed() }; s.set_partType(!0); assert_eq!((a, bits(&s).1), (28, 2), "NVENC_EXTERNAL_ME_HINT.partType"); }
        { let mut s: NVENC_EXTERNAL_ME_HINT = unsafe { ::core::mem::zeroed() }; s.set_lastofPart(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_HINT = unsafe { ::core::mem::zeroed() }; s.set_lastofPart(!0); assert_eq!((a, bits(&s).1), (30, 1), "NVENC_EXTERNAL_ME_HINT.lastofPart"); }
        { let mut s: NVENC_EXTERNAL_ME_HINT = unsafe { ::core::mem::zeroed() }; s.set_lastOfMB(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_HINT = unsafe { ::core::mem::zeroed() }; s.set_lastOfMB(!0); assert_eq!((a, bits(&s).1), (31, 1), "NVENC_EXTERNAL_ME_HINT.lastOfMB"); }
        { let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_refidx(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_refidx(!0); assert_eq!((a, bits(&s).1), (0, 5), "NVENC_EXTERNAL_ME_SB_HINT.refidx"); }
        { let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_direction(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_direction(!0); assert_eq!((a, bits(&s).1), (5, 1), "NVENC_EXTERNAL_ME_SB_HINT.direction"); }
        { let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_bi(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_bi(!0); assert_eq!((a, bits(&s).1), (6, 1), "NVENC_EXTERNAL_ME_SB_HINT.bi"); }
        { let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_partition_type(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_partition_type(!0); assert_eq!((a, bits(&s).1), (7, 3), "NVENC_EXTERNAL_ME_SB_HINT.partition_type"); }
        { let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_x8(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_x8(!0); assert_eq!((a, bits(&s).1), (10, 3), "NVENC_EXTERNAL_ME_SB_HINT.x8"); }
        { let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_last_of_cu(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_last_of_cu(!0); assert_eq!((a, bits(&s).1), (13, 1), "NVENC_EXTERNAL_ME_SB_HINT.last_of_cu"); }
        { let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_last_of_sb(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_last_of_sb(!0); assert_eq!((a, bits(&s).1), (14, 1), "NVENC_EXTERNAL_ME_SB_HINT.last_of_sb"); }
        { let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_reserved0(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_reserved0(!0); assert_eq!((a, bits(&s).1), (15, 1), "NVENC_EXTERNAL_ME_SB_HINT.reserved0"); }
        { let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_mvx(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_mvx(!0); assert_eq!((a, bits(&s).1), (16, 14), "NVENC_EXTERNAL_ME_SB_HINT.mvx"); }
        { let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_cu_size(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_cu_size(!0); assert_eq!((a, bits(&s).1), (30, 2), "NVENC_EXTERNAL_ME_SB_HINT.cu_size"); }
        { let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_mvy(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_mvy(!0); assert_eq!((a, bits(&s).1), (32, 12), "NVENC_EXTERNAL_ME_SB_HINT.mvy"); }
        { let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_y8(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_y8(!0); assert_eq!((a, bits(&s).1), (44, 3), "NVENC_EXTERNAL_ME_SB_HINT.y8"); }
        { let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_reserved1(1); let a = bits(&s).0; let mut s: NVENC_EXTERNAL_ME_SB_HINT = unsafe { ::core::mem::zeroed() }; s.set_reserved1(!0); assert_eq!((a, bits(&s).1), (47, 1), "NVENC_EXTERNAL_ME_SB_HINT.reserved1"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_enableTemporalSVC(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_enableTemporalSVC(!0); assert_eq!((a, bits(&s).1), (0, 1), "NV_ENC_CONFIG_H264.enableTemporalSVC"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_enableStereoMVC(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_enableStereoMVC(!0); assert_eq!((a, bits(&s).1), (1, 1), "NV_ENC_CONFIG_H264.enableStereoMVC"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_hierarchicalPFrames(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_hierarchicalPFrames(!0); assert_eq!((a, bits(&s).1), (2, 1), "NV_ENC_CONFIG_H264.hierarchicalPFrames"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_hierarchicalBFrames(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_hierarchicalBFrames(!0); assert_eq!((a, bits(&s).1), (3, 1), "NV_ENC_CONFIG_H264.hierarchicalBFrames"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_outputBufferingPeriodSEI(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_outputBufferingPeriodSEI(!0); assert_eq!((a, bits(&s).1), (4, 1), "NV_ENC_CONFIG_H264.outputBufferingPeriodSEI"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_outputPictureTimingSEI(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_outputPictureTimingSEI(!0); assert_eq!((a, bits(&s).1), (5, 1), "NV_ENC_CONFIG_H264.outputPictureTimingSEI"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_outputAUD(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_outputAUD(!0); assert_eq!((a, bits(&s).1), (6, 1), "NV_ENC_CONFIG_H264.outputAUD"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_disableSPSPPS(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_disableSPSPPS(!0); assert_eq!((a, bits(&s).1), (7, 1), "NV_ENC_CONFIG_H264.disableSPSPPS"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_outputFramePackingSEI(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_outputFramePackingSEI(!0); assert_eq!((a, bits(&s).1), (8, 1), "NV_ENC_CONFIG_H264.outputFramePackingSEI"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_outputRecoveryPointSEI(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_outputRecoveryPointSEI(!0); assert_eq!((a, bits(&s).1), (9, 1), "NV_ENC_CONFIG_H264.outputRecoveryPointSEI"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_enableIntraRefresh(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_enableIntraRefresh(!0); assert_eq!((a, bits(&s).1), (10, 1), "NV_ENC_CONFIG_H264.enableIntraRefresh"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_enableConstrainedEncoding(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_enableConstrainedEncoding(!0); assert_eq!((a, bits(&s).1), (11, 1), "NV_ENC_CONFIG_H264.enableConstrainedEncoding"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_repeatSPSPPS(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_repeatSPSPPS(!0); assert_eq!((a, bits(&s).1), (12, 1), "NV_ENC_CONFIG_H264.repeatSPSPPS"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_enableVFR(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_enableVFR(!0); assert_eq!((a, bits(&s).1), (13, 1), "NV_ENC_CONFIG_H264.enableVFR"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_enableLTR(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_enableLTR(!0); assert_eq!((a, bits(&s).1), (14, 1), "NV_ENC_CONFIG_H264.enableLTR"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_qpPrimeYZeroTransformBypassFlag(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_qpPrimeYZeroTransformBypassFlag(!0); assert_eq!((a, bits(&s).1), (15, 1), "NV_ENC_CONFIG_H264.qpPrimeYZeroTransformBypassFlag"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_useConstrainedIntraPred(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_useConstrainedIntraPred(!0); assert_eq!((a, bits(&s).1), (16, 1), "NV_ENC_CONFIG_H264.useConstrainedIntraPred"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_enableFillerDataInsertion(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_enableFillerDataInsertion(!0); assert_eq!((a, bits(&s).1), (17, 1), "NV_ENC_CONFIG_H264.enableFillerDataInsertion"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_disableSVCPrefixNalu(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_disableSVCPrefixNalu(!0); assert_eq!((a, bits(&s).1), (18, 1), "NV_ENC_CONFIG_H264.disableSVCPrefixNalu"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_enableScalabilityInfoSEI(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_enableScalabilityInfoSEI(!0); assert_eq!((a, bits(&s).1), (19, 1), "NV_ENC_CONFIG_H264.enableScalabilityInfoSEI"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_singleSliceIntraRefresh(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_singleSliceIntraRefresh(!0); assert_eq!((a, bits(&s).1), (20, 1), "NV_ENC_CONFIG_H264.singleSliceIntraRefresh"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_enableTimeCode(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_enableTimeCode(!0); assert_eq!((a, bits(&s).1), (21, 1), "NV_ENC_CONFIG_H264.enableTimeCode"); }
        { let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_reservedBitFields(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264 = unsafe { ::core::mem::zeroed() }; s.set_reservedBitFields(!0); assert_eq!((a, bits(&s).1), (22, 10), "NV_ENC_CONFIG_H264.reservedBitFields"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_useConstrainedIntraPred(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_useConstrainedIntraPred(!0); assert_eq!((a, bits(&s).1), (128, 1), "NV_ENC_CONFIG_HEVC.useConstrainedIntraPred"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_disableDeblockAcrossSliceBoundary(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_disableDeblockAcrossSliceBoundary(!0); assert_eq!((a, bits(&s).1), (129, 1), "NV_ENC_CONFIG_HEVC.disableDeblockAcrossSliceBoundary"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_outputBufferingPeriodSEI(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_outputBufferingPeriodSEI(!0); assert_eq!((a, bits(&s).1), (130, 1), "NV_ENC_CONFIG_HEVC.outputBufferingPeriodSEI"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_outputPictureTimingSEI(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_outputPictureTimingSEI(!0); assert_eq!((a, bits(&s).1), (131, 1), "NV_ENC_CONFIG_HEVC.outputPictureTimingSEI"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_outputAUD(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_outputAUD(!0); assert_eq!((a, bits(&s).1), (132, 1), "NV_ENC_CONFIG_HEVC.outputAUD"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_enableLTR(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_enableLTR(!0); assert_eq!((a, bits(&s).1), (133, 1), "NV_ENC_CONFIG_HEVC.enableLTR"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_disableSPSPPS(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_disableSPSPPS(!0); assert_eq!((a, bits(&s).1), (134, 1), "NV_ENC_CONFIG_HEVC.disableSPSPPS"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_repeatSPSPPS(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_repeatSPSPPS(!0); assert_eq!((a, bits(&s).1), (135, 1), "NV_ENC_CONFIG_HEVC.repeatSPSPPS"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_enableIntraRefresh(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_enableIntraRefresh(!0); assert_eq!((a, bits(&s).1), (136, 1), "NV_ENC_CONFIG_HEVC.enableIntraRefresh"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_chromaFormatIDC(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_chromaFormatIDC(!0); assert_eq!((a, bits(&s).1), (137, 2), "NV_ENC_CONFIG_HEVC.chromaFormatIDC"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_reserved3(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_reserved3(!0); assert_eq!((a, bits(&s).1), (139, 3), "NV_ENC_CONFIG_HEVC.reserved3"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_enableFillerDataInsertion(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_enableFillerDataInsertion(!0); assert_eq!((a, bits(&s).1), (142, 1), "NV_ENC_CONFIG_HEVC.enableFillerDataInsertion"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_enableConstrainedEncoding(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_enableConstrainedEncoding(!0); assert_eq!((a, bits(&s).1), (143, 1), "NV_ENC_CONFIG_HEVC.enableConstrainedEncoding"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_enableAlphaLayerEncoding(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_enableAlphaLayerEncoding(!0); assert_eq!((a, bits(&s).1), (144, 1), "NV_ENC_CONFIG_HEVC.enableAlphaLayerEncoding"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_singleSliceIntraRefresh(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_singleSliceIntraRefresh(!0); assert_eq!((a, bits(&s).1), (145, 1), "NV_ENC_CONFIG_HEVC.singleSliceIntraRefresh"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_outputRecoveryPointSEI(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_outputRecoveryPointSEI(!0); assert_eq!((a, bits(&s).1), (146, 1), "NV_ENC_CONFIG_HEVC.outputRecoveryPointSEI"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_outputTimeCodeSEI(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_outputTimeCodeSEI(!0); assert_eq!((a, bits(&s).1), (147, 1), "NV_ENC_CONFIG_HEVC.outputTimeCodeSEI"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_enableTemporalSVC(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_enableTemporalSVC(!0); assert_eq!((a, bits(&s).1), (148, 1), "NV_ENC_CONFIG_HEVC.enableTemporalSVC"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_enableMVHEVC(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_enableMVHEVC(!0); assert_eq!((a, bits(&s).1), (149, 1), "NV_ENC_CONFIG_HEVC.enableMVHEVC"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_outputHevc3DReferenceDisplayInfo(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_outputHevc3DReferenceDisplayInfo(!0); assert_eq!((a, bits(&s).1), (150, 1), "NV_ENC_CONFIG_HEVC.outputHevc3DReferenceDisplayInfo"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_outputMaxCll(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_outputMaxCll(!0); assert_eq!((a, bits(&s).1), (151, 1), "NV_ENC_CONFIG_HEVC.outputMaxCll"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_outputMasteringDisplay(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_outputMasteringDisplay(!0); assert_eq!((a, bits(&s).1), (152, 1), "NV_ENC_CONFIG_HEVC.outputMasteringDisplay"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_reserved0(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_reserved0(!0); assert_eq!((a, bits(&s).1), (153, 1), "NV_ENC_CONFIG_HEVC.reserved0"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_enableRefPicListModification(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_enableRefPicListModification(!0); assert_eq!((a, bits(&s).1), (154, 1), "NV_ENC_CONFIG_HEVC.enableRefPicListModification"); }
        { let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_reserved(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_HEVC = unsafe { ::core::mem::zeroed() }; s.set_reserved(!0); assert_eq!((a, bits(&s).1), (155, 5), "NV_ENC_CONFIG_HEVC.reserved"); }
        { let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_applyGrain(1); let a = bits(&s).0; let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_applyGrain(!0); assert_eq!((a, bits(&s).1), (0, 1), "NV_ENC_FILM_GRAIN_PARAMS_AV1.applyGrain"); }
        { let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_chromaScalingFromLuma(1); let a = bits(&s).0; let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_chromaScalingFromLuma(!0); assert_eq!((a, bits(&s).1), (1, 1), "NV_ENC_FILM_GRAIN_PARAMS_AV1.chromaScalingFromLuma"); }
        { let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_overlapFlag(1); let a = bits(&s).0; let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_overlapFlag(!0); assert_eq!((a, bits(&s).1), (2, 1), "NV_ENC_FILM_GRAIN_PARAMS_AV1.overlapFlag"); }
        { let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_clipToRestrictedRange(1); let a = bits(&s).0; let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_clipToRestrictedRange(!0); assert_eq!((a, bits(&s).1), (3, 1), "NV_ENC_FILM_GRAIN_PARAMS_AV1.clipToRestrictedRange"); }
        { let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_grainScalingMinus8(1); let a = bits(&s).0; let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_grainScalingMinus8(!0); assert_eq!((a, bits(&s).1), (4, 2), "NV_ENC_FILM_GRAIN_PARAMS_AV1.grainScalingMinus8"); }
        { let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_arCoeffLag(1); let a = bits(&s).0; let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_arCoeffLag(!0); assert_eq!((a, bits(&s).1), (6, 2), "NV_ENC_FILM_GRAIN_PARAMS_AV1.arCoeffLag"); }
        { let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_numYPoints(1); let a = bits(&s).0; let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_numYPoints(!0); assert_eq!((a, bits(&s).1), (8, 4), "NV_ENC_FILM_GRAIN_PARAMS_AV1.numYPoints"); }
        { let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_numCbPoints(1); let a = bits(&s).0; let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_numCbPoints(!0); assert_eq!((a, bits(&s).1), (12, 4), "NV_ENC_FILM_GRAIN_PARAMS_AV1.numCbPoints"); }
        { let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_numCrPoints(1); let a = bits(&s).0; let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_numCrPoints(!0); assert_eq!((a, bits(&s).1), (16, 4), "NV_ENC_FILM_GRAIN_PARAMS_AV1.numCrPoints"); }
        { let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_arCoeffShiftMinus6(1); let a = bits(&s).0; let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_arCoeffShiftMinus6(!0); assert_eq!((a, bits(&s).1), (20, 2), "NV_ENC_FILM_GRAIN_PARAMS_AV1.arCoeffShiftMinus6"); }
        { let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_grainScaleShift(1); let a = bits(&s).0; let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_grainScaleShift(!0); assert_eq!((a, bits(&s).1), (22, 2), "NV_ENC_FILM_GRAIN_PARAMS_AV1.grainScaleShift"); }
        { let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_reserved1(1); let a = bits(&s).0; let mut s: NV_ENC_FILM_GRAIN_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_reserved1(!0); assert_eq!((a, bits(&s).1), (24, 8), "NV_ENC_FILM_GRAIN_PARAMS_AV1.reserved1"); }
        { let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_outputAnnexBFormat(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_outputAnnexBFormat(!0); assert_eq!((a, bits(&s).1), (128, 1), "NV_ENC_CONFIG_AV1.outputAnnexBFormat"); }
        { let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableTimingInfo(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableTimingInfo(!0); assert_eq!((a, bits(&s).1), (129, 1), "NV_ENC_CONFIG_AV1.enableTimingInfo"); }
        { let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableDecoderModelInfo(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableDecoderModelInfo(!0); assert_eq!((a, bits(&s).1), (130, 1), "NV_ENC_CONFIG_AV1.enableDecoderModelInfo"); }
        { let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableFrameIdNumbers(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableFrameIdNumbers(!0); assert_eq!((a, bits(&s).1), (131, 1), "NV_ENC_CONFIG_AV1.enableFrameIdNumbers"); }
        { let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_disableSeqHdr(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_disableSeqHdr(!0); assert_eq!((a, bits(&s).1), (132, 1), "NV_ENC_CONFIG_AV1.disableSeqHdr"); }
        { let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_repeatSeqHdr(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_repeatSeqHdr(!0); assert_eq!((a, bits(&s).1), (133, 1), "NV_ENC_CONFIG_AV1.repeatSeqHdr"); }
        { let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableIntraRefresh(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableIntraRefresh(!0); assert_eq!((a, bits(&s).1), (134, 1), "NV_ENC_CONFIG_AV1.enableIntraRefresh"); }
        { let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_chromaFormatIDC(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_chromaFormatIDC(!0); assert_eq!((a, bits(&s).1), (135, 2), "NV_ENC_CONFIG_AV1.chromaFormatIDC"); }
        { let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableBitstreamPadding(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableBitstreamPadding(!0); assert_eq!((a, bits(&s).1), (137, 1), "NV_ENC_CONFIG_AV1.enableBitstreamPadding"); }
        { let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableCustomTileConfig(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableCustomTileConfig(!0); assert_eq!((a, bits(&s).1), (138, 1), "NV_ENC_CONFIG_AV1.enableCustomTileConfig"); }
        { let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableFilmGrainParams(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableFilmGrainParams(!0); assert_eq!((a, bits(&s).1), (139, 1), "NV_ENC_CONFIG_AV1.enableFilmGrainParams"); }
        { let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableLTR(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableLTR(!0); assert_eq!((a, bits(&s).1), (140, 1), "NV_ENC_CONFIG_AV1.enableLTR"); }
        { let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableTemporalSVC(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableTemporalSVC(!0); assert_eq!((a, bits(&s).1), (141, 1), "NV_ENC_CONFIG_AV1.enableTemporalSVC"); }
        { let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_outputMaxCll(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_outputMaxCll(!0); assert_eq!((a, bits(&s).1), (142, 1), "NV_ENC_CONFIG_AV1.outputMaxCll"); }
        { let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_outputMasteringDisplay(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_outputMasteringDisplay(!0); assert_eq!((a, bits(&s).1), (143, 1), "NV_ENC_CONFIG_AV1.outputMasteringDisplay"); }
        { let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_reserved4(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_reserved4(!0); assert_eq!((a, bits(&s).1), (144, 2), "NV_ENC_CONFIG_AV1.reserved4"); }
        { let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_reserved(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_AV1 = unsafe { ::core::mem::zeroed() }; s.set_reserved(!0); assert_eq!((a, bits(&s).1), (146, 14), "NV_ENC_CONFIG_AV1.reserved"); }
        { let mut s: NV_ENC_CONFIG_H264_MEONLY = unsafe { ::core::mem::zeroed() }; s.set_disablePartition16x16(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264_MEONLY = unsafe { ::core::mem::zeroed() }; s.set_disablePartition16x16(!0); assert_eq!((a, bits(&s).1), (0, 1), "NV_ENC_CONFIG_H264_MEONLY.disablePartition16x16"); }
        { let mut s: NV_ENC_CONFIG_H264_MEONLY = unsafe { ::core::mem::zeroed() }; s.set_disablePartition8x16(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264_MEONLY = unsafe { ::core::mem::zeroed() }; s.set_disablePartition8x16(!0); assert_eq!((a, bits(&s).1), (1, 1), "NV_ENC_CONFIG_H264_MEONLY.disablePartition8x16"); }
        { let mut s: NV_ENC_CONFIG_H264_MEONLY = unsafe { ::core::mem::zeroed() }; s.set_disablePartition16x8(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264_MEONLY = unsafe { ::core::mem::zeroed() }; s.set_disablePartition16x8(!0); assert_eq!((a, bits(&s).1), (2, 1), "NV_ENC_CONFIG_H264_MEONLY.disablePartition16x8"); }
        { let mut s: NV_ENC_CONFIG_H264_MEONLY = unsafe { ::core::mem::zeroed() }; s.set_disablePartition8x8(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264_MEONLY = unsafe { ::core::mem::zeroed() }; s.set_disablePartition8x8(!0); assert_eq!((a, bits(&s).1), (3, 1), "NV_ENC_CONFIG_H264_MEONLY.disablePartition8x8"); }
        { let mut s: NV_ENC_CONFIG_H264_MEONLY = unsafe { ::core::mem::zeroed() }; s.set_disableIntraSearch(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264_MEONLY = unsafe { ::core::mem::zeroed() }; s.set_disableIntraSearch(!0); assert_eq!((a, bits(&s).1), (4, 1), "NV_ENC_CONFIG_H264_MEONLY.disableIntraSearch"); }
        { let mut s: NV_ENC_CONFIG_H264_MEONLY = unsafe { ::core::mem::zeroed() }; s.set_bStereoEnable(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264_MEONLY = unsafe { ::core::mem::zeroed() }; s.set_bStereoEnable(!0); assert_eq!((a, bits(&s).1), (5, 1), "NV_ENC_CONFIG_H264_MEONLY.bStereoEnable"); }
        { let mut s: NV_ENC_CONFIG_H264_MEONLY = unsafe { ::core::mem::zeroed() }; s.set_reserved(1); let a = bits(&s).0; let mut s: NV_ENC_CONFIG_H264_MEONLY = unsafe { ::core::mem::zeroed() }; s.set_reserved(!0); assert_eq!((a, bits(&s).1), (6, 26), "NV_ENC_CONFIG_H264_MEONLY.reserved"); }
        { let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_reportSliceOffsets(1); let a = bits(&s).0; let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_reportSliceOffsets(!0); assert_eq!((a, bits(&s).1), (544, 1), "NV_ENC_INITIALIZE_PARAMS.reportSliceOffsets"); }
        { let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableSubFrameWrite(1); let a = bits(&s).0; let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableSubFrameWrite(!0); assert_eq!((a, bits(&s).1), (545, 1), "NV_ENC_INITIALIZE_PARAMS.enableSubFrameWrite"); }
        { let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableExternalMEHints(1); let a = bits(&s).0; let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableExternalMEHints(!0); assert_eq!((a, bits(&s).1), (546, 1), "NV_ENC_INITIALIZE_PARAMS.enableExternalMEHints"); }
        { let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableMEOnlyMode(1); let a = bits(&s).0; let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableMEOnlyMode(!0); assert_eq!((a, bits(&s).1), (547, 1), "NV_ENC_INITIALIZE_PARAMS.enableMEOnlyMode"); }
        { let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableWeightedPrediction(1); let a = bits(&s).0; let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableWeightedPrediction(!0); assert_eq!((a, bits(&s).1), (548, 1), "NV_ENC_INITIALIZE_PARAMS.enableWeightedPrediction"); }
        { let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_splitEncodeMode(1); let a = bits(&s).0; let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_splitEncodeMode(!0); assert_eq!((a, bits(&s).1), (549, 4), "NV_ENC_INITIALIZE_PARAMS.splitEncodeMode"); }
        { let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableOutputInVidmem(1); let a = bits(&s).0; let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableOutputInVidmem(!0); assert_eq!((a, bits(&s).1), (553, 1), "NV_ENC_INITIALIZE_PARAMS.enableOutputInVidmem"); }
        { let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableReconFrameOutput(1); let a = bits(&s).0; let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableReconFrameOutput(!0); assert_eq!((a, bits(&s).1), (554, 1), "NV_ENC_INITIALIZE_PARAMS.enableReconFrameOutput"); }
        { let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableOutputStats(1); let a = bits(&s).0; let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableOutputStats(!0); assert_eq!((a, bits(&s).1), (555, 1), "NV_ENC_INITIALIZE_PARAMS.enableOutputStats"); }
        { let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableUniDirectionalB(1); let a = bits(&s).0; let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_enableUniDirectionalB(!0); assert_eq!((a, bits(&s).1), (556, 1), "NV_ENC_INITIALIZE_PARAMS.enableUniDirectionalB"); }
        { let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_reservedBitFields(1); let a = bits(&s).0; let mut s: NV_ENC_INITIALIZE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_reservedBitFields(!0); assert_eq!((a, bits(&s).1), (557, 19), "NV_ENC_INITIALIZE_PARAMS.reservedBitFields"); }
        { let mut s: NV_ENC_RECONFIGURE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_resetEncoder(1); let a = bits(&s).0; let mut s: NV_ENC_RECONFIGURE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_resetEncoder(!0); assert_eq!((a, bits(&s).1), (14464, 1), "NV_ENC_RECONFIGURE_PARAMS.resetEncoder"); }
        { let mut s: NV_ENC_RECONFIGURE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_forceIDR(1); let a = bits(&s).0; let mut s: NV_ENC_RECONFIGURE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_forceIDR(!0); assert_eq!((a, bits(&s).1), (14465, 1), "NV_ENC_RECONFIGURE_PARAMS.forceIDR"); }
        { let mut s: NV_ENC_RECONFIGURE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_reserved1(1); let a = bits(&s).0; let mut s: NV_ENC_RECONFIGURE_PARAMS = unsafe { ::core::mem::zeroed() }; s.set_reserved1(!0); assert_eq!((a, bits(&s).1), (14466, 30), "NV_ENC_RECONFIGURE_PARAMS.reserved1"); }
        { let mut s: NV_ENC_PIC_PARAMS_H264 = unsafe { ::core::mem::zeroed() }; s.set_constrainedFrame(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_H264 = unsafe { ::core::mem::zeroed() }; s.set_constrainedFrame(!0); assert_eq!((a, bits(&s).1), (160, 1), "NV_ENC_PIC_PARAMS_H264.constrainedFrame"); }
        { let mut s: NV_ENC_PIC_PARAMS_H264 = unsafe { ::core::mem::zeroed() }; s.set_sliceModeDataUpdate(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_H264 = unsafe { ::core::mem::zeroed() }; s.set_sliceModeDataUpdate(!0); assert_eq!((a, bits(&s).1), (161, 1), "NV_ENC_PIC_PARAMS_H264.sliceModeDataUpdate"); }
        { let mut s: NV_ENC_PIC_PARAMS_H264 = unsafe { ::core::mem::zeroed() }; s.set_ltrMarkFrame(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_H264 = unsafe { ::core::mem::zeroed() }; s.set_ltrMarkFrame(!0); assert_eq!((a, bits(&s).1), (162, 1), "NV_ENC_PIC_PARAMS_H264.ltrMarkFrame"); }
        { let mut s: NV_ENC_PIC_PARAMS_H264 = unsafe { ::core::mem::zeroed() }; s.set_ltrUseFrames(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_H264 = unsafe { ::core::mem::zeroed() }; s.set_ltrUseFrames(!0); assert_eq!((a, bits(&s).1), (163, 1), "NV_ENC_PIC_PARAMS_H264.ltrUseFrames"); }
        { let mut s: NV_ENC_PIC_PARAMS_H264 = unsafe { ::core::mem::zeroed() }; s.set_reservedBitFields(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_H264 = unsafe { ::core::mem::zeroed() }; s.set_reservedBitFields(!0); assert_eq!((a, bits(&s).1), (164, 28), "NV_ENC_PIC_PARAMS_H264.reservedBitFields"); }
        { let mut s: NV_ENC_PIC_PARAMS_HEVC = unsafe { ::core::mem::zeroed() }; s.set_constrainedFrame(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_HEVC = unsafe { ::core::mem::zeroed() }; s.set_constrainedFrame(!0); assert_eq!((a, bits(&s).1), (128, 1), "NV_ENC_PIC_PARAMS_HEVC.constrainedFrame"); }
        { let mut s: NV_ENC_PIC_PARAMS_HEVC = unsafe { ::core::mem::zeroed() }; s.set_sliceModeDataUpdate(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_HEVC = unsafe { ::core::mem::zeroed() }; s.set_sliceModeDataUpdate(!0); assert_eq!((a, bits(&s).1), (129, 1), "NV_ENC_PIC_PARAMS_HEVC.sliceModeDataUpdate"); }
        { let mut s: NV_ENC_PIC_PARAMS_HEVC = unsafe { ::core::mem::zeroed() }; s.set_ltrMarkFrame(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_HEVC = unsafe { ::core::mem::zeroed() }; s.set_ltrMarkFrame(!0); assert_eq!((a, bits(&s).1), (130, 1), "NV_ENC_PIC_PARAMS_HEVC.ltrMarkFrame"); }
        { let mut s: NV_ENC_PIC_PARAMS_HEVC = unsafe { ::core::mem::zeroed() }; s.set_ltrUseFrames(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_HEVC = unsafe { ::core::mem::zeroed() }; s.set_ltrUseFrames(!0); assert_eq!((a, bits(&s).1), (131, 1), "NV_ENC_PIC_PARAMS_HEVC.ltrUseFrames"); }
        { let mut s: NV_ENC_PIC_PARAMS_HEVC = unsafe { ::core::mem::zeroed() }; s.set_temporalConfigUpdate(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_HEVC = unsafe { ::core::mem::zeroed() }; s.set_temporalConfigUpdate(!0); assert_eq!((a, bits(&s).1), (132, 1), "NV_ENC_PIC_PARAMS_HEVC.temporalConfigUpdate"); }
        { let mut s: NV_ENC_PIC_PARAMS_HEVC = unsafe { ::core::mem::zeroed() }; s.set_reservedBitFields(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_HEVC = unsafe { ::core::mem::zeroed() }; s.set_reservedBitFields(!0); assert_eq!((a, bits(&s).1), (133, 27), "NV_ENC_PIC_PARAMS_HEVC.reservedBitFields"); }
        { let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_goldenFrameFlag(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_goldenFrameFlag(!0); assert_eq!((a, bits(&s).1), (128, 1), "NV_ENC_PIC_PARAMS_AV1.goldenFrameFlag"); }
        { let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_arfFrameFlag(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_arfFrameFlag(!0); assert_eq!((a, bits(&s).1), (129, 1), "NV_ENC_PIC_PARAMS_AV1.arfFrameFlag"); }
        { let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_arf2FrameFlag(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_arf2FrameFlag(!0); assert_eq!((a, bits(&s).1), (130, 1), "NV_ENC_PIC_PARAMS_AV1.arf2FrameFlag"); }
        { let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_bwdFrameFlag(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_bwdFrameFlag(!0); assert_eq!((a, bits(&s).1), (131, 1), "NV_ENC_PIC_PARAMS_AV1.bwdFrameFlag"); }
        { let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_overlayFrameFlag(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_overlayFrameFlag(!0); assert_eq!((a, bits(&s).1), (132, 1), "NV_ENC_PIC_PARAMS_AV1.overlayFrameFlag"); }
        { let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_showExistingFrameFlag(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_showExistingFrameFlag(!0); assert_eq!((a, bits(&s).1), (133, 1), "NV_ENC_PIC_PARAMS_AV1.showExistingFrameFlag"); }
        { let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_errorResilientModeFlag(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_errorResilientModeFlag(!0); assert_eq!((a, bits(&s).1), (134, 1), "NV_ENC_PIC_PARAMS_AV1.errorResilientModeFlag"); }
        { let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_tileConfigUpdate(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_tileConfigUpdate(!0); assert_eq!((a, bits(&s).1), (135, 1), "NV_ENC_PIC_PARAMS_AV1.tileConfigUpdate"); }
        { let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableCustomTileConfig(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_enableCustomTileConfig(!0); assert_eq!((a, bits(&s).1), (136, 1), "NV_ENC_PIC_PARAMS_AV1.enableCustomTileConfig"); }
        { let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_filmGrainParamsUpdate(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_filmGrainParamsUpdate(!0); assert_eq!((a, bits(&s).1), (137, 1), "NV_ENC_PIC_PARAMS_AV1.filmGrainParamsUpdate"); }
        { let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_ltrMarkFrame(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_ltrMarkFrame(!0); assert_eq!((a, bits(&s).1), (138, 1), "NV_ENC_PIC_PARAMS_AV1.ltrMarkFrame"); }
        { let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_ltrUseFrames(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_ltrUseFrames(!0); assert_eq!((a, bits(&s).1), (139, 1), "NV_ENC_PIC_PARAMS_AV1.ltrUseFrames"); }
        { let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_temporalConfigUpdate(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_temporalConfigUpdate(!0); assert_eq!((a, bits(&s).1), (140, 1), "NV_ENC_PIC_PARAMS_AV1.temporalConfigUpdate"); }
        { let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_reservedBitFields(1); let a = bits(&s).0; let mut s: NV_ENC_PIC_PARAMS_AV1 = unsafe { ::core::mem::zeroed() }; s.set_reservedBitFields(!0); assert_eq!((a, bits(&s).1), (141, 19), "NV_ENC_PIC_PARAMS_AV1.reservedBitFields"); }
        { let mut s: NV_ENC_LOCK_BITSTREAM = unsafe { ::core::mem::zeroed() }; s.set_doNotWait(1); let a = bits(&s).0; let mut s: NV_ENC_LOCK_BITSTREAM = unsafe { ::core::mem::zeroed() }; s.set_doNotWait(!0); assert_eq!((a, bits(&s).1), (32, 1), "NV_ENC_LOCK_BITSTREAM.doNotWait"); }
        { let mut s: NV_ENC_LOCK_BITSTREAM = unsafe { ::core::mem::zeroed() }; s.set_ltrFrame(1); let a = bits(&s).0; let mut s: NV_ENC_LOCK_BITSTREAM = unsafe { ::core::mem::zeroed() }; s.set_ltrFrame(!0); assert_eq!((a, bits(&s).1), (33, 1), "NV_ENC_LOCK_BITSTREAM.ltrFrame"); }
        { let mut s: NV_ENC_LOCK_BITSTREAM = unsafe { ::core::mem::zeroed() }; s.set_getRCStats(1); let a = bits(&s).0; let mut s: NV_ENC_LOCK_BITSTREAM = unsafe { ::core::mem::zeroed() }; s.set_getRCStats(!0); assert_eq!((a, bits(&s).1), (34, 1), "NV_ENC_LOCK_BITSTREAM.getRCStats"); }
        { let mut s: NV_ENC_LOCK_BITSTREAM = unsafe { ::core::mem::zeroed() }; s.set_reservedBitFields(1); let a = bits(&s).0; let mut s: NV_ENC_LOCK_BITSTREAM = unsafe { ::core::mem::zeroed() }; s.set_reservedBitFields(!0); assert_eq!((a, bits(&s).1), (35, 29), "NV_ENC_LOCK_BITSTREAM.reservedBitFields"); }
        { let mut s: NV_ENC_LOCK_INPUT_BUFFER = unsafe { ::core::mem::zeroed() }; s.set_doNotWait(1); let a = bits(&s).0; let mut s: NV_ENC_LOCK_INPUT_BUFFER = unsafe { ::core::mem::zeroed() }; s.set_doNotWait(!0); assert_eq!((a, bits(&s).1), (32, 1), "NV_ENC_LOCK_INPUT_BUFFER.doNotWait"); }
        { let mut s: NV_ENC_LOCK_INPUT_BUFFER = unsafe { ::core::mem::zeroed() }; s.set_reservedBitFields(1); let a = bits(&s).0; let mut s: NV_ENC_LOCK_INPUT_BUFFER = unsafe { ::core::mem::zeroed() }; s.set_reservedBitFields(!0); assert_eq!((a, bits(&s).1), (33, 31), "NV_ENC_LOCK_INPUT_BUFFER.reservedBitFields"); }
        { let mut s: NV_ENC_FENCE_POINT_D3D12 = unsafe { ::core::mem::zeroed() }; s.set_bWait(1); let a = bits(&s).0; let mut s: NV_ENC_FENCE_POINT_D3D12 = unsafe { ::core::mem::zeroed() }; s.set_bWait(!0); assert_eq!((a, bits(&s).1), (256, 1), "NV_ENC_FENCE_POINT_D3D12.bWait"); }
        { let mut s: NV_ENC_FENCE_POINT_D3D12 = unsafe { ::core::mem::zeroed() }; s.set_bSignal(1); let a = bits(&s).0; let mut s: NV_ENC_FENCE_POINT_D3D12 = unsafe { ::core::mem::zeroed() }; s.set_bSignal(!0); assert_eq!((a, bits(&s).1), (257, 1), "NV_ENC_FENCE_POINT_D3D12.bSignal"); }
        { let mut s: NV_ENC_FENCE_POINT_D3D12 = unsafe { ::core::mem::zeroed() }; s.set_reservedBitField(1); let a = bits(&s).0; let mut s: NV_ENC_FENCE_POINT_D3D12 = unsafe { ::core::mem::zeroed() }; s.set_reservedBitField(!0); assert_eq!((a, bits(&s).1), (258, 30), "NV_ENC_FENCE_POINT_D3D12.reservedBitField"); }
        { let mut s: NV_ENC_STAT = unsafe { ::core::mem::zeroed() }; s.set_ltrFrame(1); let a = bits(&s).0; let mut s: NV_ENC_STAT = unsafe { ::core::mem::zeroed() }; s.set_ltrFrame(!0); assert_eq!((a, bits(&s).1), (800, 1), "NV_ENC_STAT.ltrFrame"); }
        { let mut s: NV_ENC_STAT = unsafe { ::core::mem::zeroed() }; s.set_reservedBitFields(1); let a = bits(&s).0; let mut s: NV_ENC_STAT = unsafe { ::core::mem::zeroed() }; s.set_reservedBitFields(!0); assert_eq!((a, bits(&s).1), (801, 31), "NV_ENC_STAT.reservedBitFields"); }
    }
}
