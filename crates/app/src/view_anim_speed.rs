//! How fast a view change eases (#7556): the Slow, Normal and Fast words of the
//! Settings window, kept in `view.json`. A word that this build does not know is
//! the default, never a refusal of the whole file.
//! Provenance: our own setting; the three speeds are our own choice.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ViewAnimSpeed {
    Slow,
    #[default]
    Normal,
    Fast,
}

impl ViewAnimSpeed {
    pub const ALL: [Self; 3] = [Self::Slow, Self::Normal, Self::Fast];

    /// The time of one view change, in seconds.
    #[must_use]
    pub const fn seconds(self) -> f64 {
        match self {
            Self::Slow => 0.7,
            Self::Normal => 0.4,
            Self::Fast => 0.2,
        }
    }

    /// The file word and the segment text in one.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Slow => "Slow",
            Self::Normal => "Normal",
            Self::Fast => "Fast",
        }
    }
}

impl Serialize for ViewAnimSpeed {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.word())
    }
}

impl<'de> Deserialize<'de> for ViewAnimSpeed {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(d)?;
        let found = v.as_str().and_then(|w| Self::ALL.into_iter().find(|x| x.word() == w));
        if found.is_none() {
            tracing::warn!("view settings: '{v}' is not a view animation speed - using Normal");
        }
        Ok(found.unwrap_or_default())
    }
}
