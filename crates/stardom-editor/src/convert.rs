//! RON file ⇄ JSON tree, through the core types so a file can only be saved
//! when it still deserializes as what the game expects.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use stardom_core::award::AwardDef;
use stardom_core::crisis::CrisisDef;
use stardom_core::data_loader::ArtistDefinition;
use stardom_core::gig::GigDef;
use stardom_core::job::JobDef;
use stardom_core::leisure::{PhotoShootDef, TripDef};
use stardom_core::location::LocationDef;
use stardom_core::narrative::ScriptDef;
use stardom_core::office::OfficeUpgradeDef;
use stardom_core::outfit::OutfitDef;
use stardom_core::recruitment::ArtistProspect;
use stardom_core::training::TrainingDef;
use stardom_core::validate::DataKind;

/// Run `$f::<T>` with the Rust type that `$kind` files hold.
macro_rules! dispatch {
    ($kind:expr, $f:ident, $arg:expr) => {
        match $kind {
            DataKind::SampleArtist => $f::<ArtistDefinition>($arg),
            DataKind::Prospects => $f::<Vec<ArtistProspect>>($arg),
            DataKind::Awards => $f::<Vec<AwardDef>>($arg),
            DataKind::Crises => $f::<Vec<CrisisDef>>($arg),
            DataKind::Gigs => $f::<Vec<GigDef>>($arg),
            DataKind::Jobs => $f::<Vec<JobDef>>($arg),
            DataKind::Locations => $f::<Vec<LocationDef>>($arg),
            DataKind::Offices => $f::<Vec<OfficeUpgradeDef>>($arg),
            DataKind::Outfits => $f::<Vec<OutfitDef>>($arg),
            DataKind::PhotoShoots => $f::<Vec<PhotoShootDef>>($arg),
            DataKind::Scripts => $f::<Vec<ScriptDef>>($arg),
            DataKind::Training => $f::<Vec<TrainingDef>>($arg),
            DataKind::Trips => $f::<Vec<TripDef>>($arg),
        }
    };
}

fn ron_to_json<T: Serialize + DeserializeOwned>(text: &str) -> Result<Value, String> {
    let typed: T = ron::from_str(text).map_err(|e| e.to_string())?;
    serde_json::to_value(&typed).map_err(|e| e.to_string())
}

fn json_to_ron<T: Serialize + DeserializeOwned>(value: &Value) -> Result<String, String> {
    let typed: T = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
    let pretty = ron::ser::PrettyConfig::new()
        .struct_names(true)
        .indentor("    ".to_string());
    ron::ser::to_string_pretty(&typed, pretty).map_err(|e| e.to_string())
}

/// A data file split into its leading comment block and its contents.
pub struct Document {
    pub header: String,
    pub value: Value,
}

/// Parse a data file's text as `kind`.
pub fn load(kind: DataKind, text: &str) -> Result<Document, String> {
    let header: String = text
        .lines()
        .take_while(|l| l.trim_start().starts_with("//") || l.trim().is_empty())
        .filter(|l| !l.trim().is_empty())
        .map(|l| format!("{l}\n"))
        .collect();
    let value = dispatch!(kind, ron_to_json, text)?;
    Ok(Document { header, value })
}

/// Check `value` against `kind`'s type and render the file text (header kept).
pub fn render(kind: DataKind, doc: &Document) -> Result<String, String> {
    let body = dispatch!(kind, json_to_ron, &doc.value)?;
    Ok(format!("{}{}\n", doc.header, body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use stardom_core::validate::data_files;
    use std::path::Path;

    /// Saving any data file unchanged must keep its meaning and its header.
    #[test]
    fn every_data_file_round_trips() {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let files = data_files(&data);
        assert!(!files.is_empty());
        for (rel, path) in files {
            let kind = DataKind::of(&rel).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            let doc = load(kind, &text).unwrap_or_else(|e| panic!("{rel}: {e}"));
            let saved = render(kind, &doc).unwrap_or_else(|e| panic!("{rel}: {e}"));
            let again = load(kind, &saved).unwrap_or_else(|e| panic!("{rel} (saved): {e}"));
            assert_eq!(doc.value, again.value, "{rel}");
            assert_eq!(doc.header, again.header, "{rel}");
        }
    }

    #[test]
    fn invalid_edit_is_rejected_with_the_variant_list() {
        let text = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/gigs/default_gigs.ron"),
        )
        .unwrap();
        let mut doc = load(DataKind::Gigs, &text).unwrap();
        doc.value[0]["category"] = Value::String("Musc".into());
        let err = render(DataKind::Gigs, &doc).unwrap_err();
        assert!(err.contains("Music"), "{err}");
    }
}
