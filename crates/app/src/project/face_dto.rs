//! The Face records of a project file: the hole law (M13.11, moved out of
//! `params.rs` by #7910 for the 400-line law) and the row direction (#7910).
//! Provenance: our own file format; no vendor material.

use serde::{Deserialize, Serialize};

use crate::machining2d::{FaceHoles, FaceRows};

/// The facing hole law (M13.11): `lift` is the default and absent from
/// the file, so a legacy save stays byte-identical and reads as the
/// safe law; `cut_air` and `through` are the user's own choices.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FaceHolesDto {
    #[default]
    Lift,
    CutAir,
    Through,
}

impl FaceHolesDto {
    pub(super) fn is_default(&self) -> bool {
        *self == FaceHolesDto::Lift
    }
}

impl From<FaceHoles> for FaceHolesDto {
    fn from(h: FaceHoles) -> Self {
        match h {
            FaceHoles::Lift => FaceHolesDto::Lift,
            FaceHoles::CutAir => FaceHolesDto::CutAir,
            FaceHoles::Through => FaceHolesDto::Through,
        }
    }
}

impl From<FaceHolesDto> for FaceHoles {
    fn from(h: FaceHolesDto) -> Self {
        match h {
            FaceHolesDto::Lift => FaceHoles::Lift,
            FaceHolesDto::CutAir => FaceHoles::CutAir,
            FaceHolesDto::Through => FaceHoles::Through,
        }
    }
}

/// Which way a Face's rows run (#7910): `along_x` is the default and
/// absent from the file, so every earlier save stays byte-identical and
/// keeps its rows; a new Face writes `auto`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FaceRowsDto {
    #[default]
    AlongX,
    AlongY,
    Auto,
}

impl FaceRowsDto {
    pub(super) fn is_default(&self) -> bool {
        *self == FaceRowsDto::AlongX
    }
}

impl From<FaceRows> for FaceRowsDto {
    fn from(r: FaceRows) -> Self {
        match r {
            FaceRows::AlongX => FaceRowsDto::AlongX,
            FaceRows::AlongY => FaceRowsDto::AlongY,
            FaceRows::Auto => FaceRowsDto::Auto,
        }
    }
}

impl From<FaceRowsDto> for FaceRows {
    fn from(r: FaceRowsDto) -> Self {
        match r {
            FaceRowsDto::AlongX => FaceRows::AlongX,
            FaceRowsDto::AlongY => FaceRows::AlongY,
            FaceRowsDto::Auto => FaceRows::Auto,
        }
    }
}
