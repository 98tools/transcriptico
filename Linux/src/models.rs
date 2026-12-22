pub use crate::config::models_dir;
use flate2::read::GzDecoder;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const HF_BASE: &str =
    "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models";

pub const SHARED_FILES: &[&str] = &["tinylid.bin.gz", "silero_vad.onnx.gz", "tinypar.tpar.gz"];

pub const PACKS: &[&str] = &[
    "am",
    "ar",
    "be",
    "bg-sr-hr-bs-sl-mk",
    "bn",
    "el",
    "en-es-it-pt",
    "en-fa",
    "en-km",
    "en-ru-uk",
    "fa",
    "fr-de",
    "gu-bn-pa-si-or-as",
    "he",
    "hi-mr-ur",
    "hu-fi-et",
    "id-ms",
    "ja",
    "ka-hy",
    "kk-ky",
    "ko",
    "ku",
    "lt-lv",
    "mn",
    "my",
    "nl-sv-no-da-is-af",
    "pl-cs-sk",
    "ro-sq",
    "ta-te-kn-ml",
    "tg",
    "th-lo",
    "tk",
    "tr-az",
    "tt-ba",
    "uz",
    "vi",
    "yue",
    "zh",
];

/// Language code, English name, preferred TinyASR pack.
pub const LANGUAGES: &[(&str, &str, &str)] = &[
    ("en", "English", "en-ru-uk"),
    ("ru", "Russian", "en-ru-uk"),
    ("uk", "Ukrainian", "en-ru-uk"),
    ("es", "Spanish", "en-es-it-pt"),
    ("it", "Italian", "en-es-it-pt"),
    ("pt", "Portuguese", "en-es-it-pt"),
    ("fr", "French", "fr-de"),
    ("de", "German", "fr-de"),
    ("ar", "Arabic", "ar"),
    ("fa", "Persian", "fa"),
    ("zh", "Chinese", "zh"),
    ("yue", "Cantonese", "yue"),
    ("ja", "Japanese", "ja"),
    ("ko", "Korean", "ko"),
    ("hi", "Hindi", "hi-mr-ur"),
    ("mr", "Marathi", "hi-mr-ur"),
    ("ur", "Urdu", "hi-mr-ur"),
    ("bn", "Bengali", "bn"),
    ("tr", "Turkish", "tr-az"),
    ("az", "Azerbaijani", "tr-az"),
    ("pl", "Polish", "pl-cs-sk"),
    ("cs", "Czech", "pl-cs-sk"),
    ("sk", "Slovak", "pl-cs-sk"),
    ("id", "Indonesian", "id-ms"),
    ("ms", "Malay", "id-ms"),
    ("vi", "Vietnamese", "vi"),
    ("th", "Thai", "th-lo"),
    ("lo", "Lao", "th-lo"),
    ("nl", "Dutch", "nl-sv-no-da-is-af"),
    ("sv", "Swedish", "nl-sv-no-da-is-af"),
    ("no", "Norwegian", "nl-sv-no-da-is-af"),
    ("nb", "Norwegian Bokmål", "nl-sv-no-da-is-af"),
    ("nn", "Norwegian Nynorsk", "nl-sv-no-da-is-af"),
    ("da", "Danish", "nl-sv-no-da-is-af"),
    ("is", "Icelandic", "nl-sv-no-da-is-af"),
    ("af", "Afrikaans", "nl-sv-no-da-is-af"),
    ("hu", "Hungarian", "hu-fi-et"),
    ("fi", "Finnish", "hu-fi-et"),
    ("et", "Estonian", "hu-fi-et"),
    ("el", "Greek", "el"),
    ("he", "Hebrew", "he"),
    ("ro", "Romanian", "ro-sq"),
    ("sq", "Albanian", "ro-sq"),
    ("bg", "Bulgarian", "bg-sr-hr-bs-sl-mk"),
    ("sr", "Serbian", "bg-sr-hr-bs-sl-mk"),
    ("hr", "Croatian", "bg-sr-hr-bs-sl-mk"),
    ("bs", "Bosnian", "bg-sr-hr-bs-sl-mk"),
    ("sl", "Slovenian", "bg-sr-hr-bs-sl-mk"),
    ("mk", "Macedonian", "bg-sr-hr-bs-sl-mk"),
    ("ta", "Tamil", "ta-te-kn-ml"),
    ("te", "Telugu", "ta-te-kn-ml"),
    ("kn", "Kannada", "ta-te-kn-ml"),
    ("ml", "Malayalam", "ta-te-kn-ml"),
    ("gu", "Gujarati", "gu-bn-pa-si-or-as"),
    ("pa", "Punjabi", "gu-bn-pa-si-or-as"),
    ("si", "Sinhala", "gu-bn-pa-si-or-as"),
    ("or", "Odia", "gu-bn-pa-si-or-as"),
    ("as", "Assamese", "gu-bn-pa-si-or-as"),
    ("uz", "Uzbek", "uz"),
    ("kk", "Kazakh", "kk-ky"),
    ("ky", "Kyrgyz", "kk-ky"),
    ("ka", "Georgian", "ka-hy"),
    ("hy", "Armenian", "ka-hy"),
    ("lt", "Lithuanian", "lt-lv"),
    ("lv", "Latvian", "lt-lv"),
    ("be", "Belarusian", "be"),
    ("am", "Amharic", "am"),
    ("my", "Burmese", "my"),
    ("km", "Khmer", "en-km"),
    ("ku", "Kurdish", "ku"),
    ("tg", "Tajik", "tg"),
    ("tk", "Turkmen", "tk"),
    ("tt", "Tatar", "tt-ba"),
    ("ba", "Bashkir", "tt-ba"),
    ("mn", "Mongolian", "mn"),
];

pub fn normalize_lang(code: &str) -> String {
    let lower = code.trim().to_ascii_lowercase().replace('_', "-");
    let base = lower.split('-').next().unwrap_or(&lower);
    match lower.as_str() {
        "ckb" | "ku-sorani" => "ku".into(),
        "kmr" | "ku-kurmanji" => "ku".into(),
        "iw" => "he".into(),
        "in" => "id".into(),
        "nb" | "nn" => "no".into(),
        "cmn" | "zh-cn" | "zh-hans" | "zh-tw" | "zh-hant" => "zh".into(),
        "fil" => "en".into(),
        other if other.starts_with("uz") => "uz".into(),
        other if other.starts_with("sr") => "sr".into(),
        other if other.starts_with("ja") => "ja".into(),
        other if other.starts_with("zh") => "zh".into(),
        _ => base.to_string(),
    }
}

pub fn language_name(code: &str) -> String {
    let n = normalize_lang(code);
    LANGUAGES
        .iter()
        .find(|(c, _, _)| *c == n)
        .map(|(_, name, _)| (*name).to_string())
        .unwrap_or(n)
}

pub fn pack_for_lang(code: &str) -> Option<&'static str> {
    let n = normalize_lang(code);
    LANGUAGES
        .iter()
        .find(|(c, _, _)| *c == n)
        .map(|(_, _, pack)| *pack)
}

pub fn default_pack_for_ui() -> &'static str {
    "en-ru-uk"
}

pub fn unpacked_name(gz_name: &str) -> String {
    gz_name.trim_end_matches(".gz").to_string()
}

pub fn shared_ready() -> bool {
    let dir = models_dir();
    dir.join("tinylid.bin").is_file()
        && dir.join("silero_vad.onnx").is_file()
        && dir.join("tinypar.tpar").is_file()
}

pub fn pack_ready(pack: &str) -> bool {
    models_dir().join(format!("{pack}.tzf")).is_file()
}

pub fn missing_shared() -> Vec<&'static str> {
    SHARED_FILES
        .iter()
        .copied()
        .filter(|gz| !models_dir().join(unpacked_name(gz)).is_file())
        .collect()
}

pub fn missing_packs() -> Vec<&'static str> {
    PACKS.iter().copied().filter(|p| !pack_ready(p)).collect()
}

pub fn downloaded_languages() -> Vec<String> {
    LANGUAGES
        .iter()
        .filter(|(_, _, pack)| pack_ready(pack))
        .map(|(code, _, _)| (*code).to_string())
        .collect()
}

pub fn packs_for_langs(langs: &[String]) -> Vec<String> {
    let mut packs = Vec::new();
    for lang in langs {
        if let Some(pack) = pack_for_lang(lang) {
            if !packs.iter().any(|p| p == pack) {
                packs.push(pack.to_string());
            }
        }
    }
    packs
}

pub fn ensure_dir() -> std::io::Result<PathBuf> {
    let dir = models_dir();
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn https_agent() -> Result<ureq::Agent, String> {
    let tls = native_tls::TlsConnector::new().map_err(|e| format!("tls: {e}"))?;
    Ok(ureq::AgentBuilder::new()
        .tls_connector(std::sync::Arc::new(tls))
        .build())
}

pub fn download_and_unpack(
    gz_name: &str,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<PathBuf, String> {
    let dir = ensure_dir().map_err(|e| e.to_string())?;
    let dest = dir.join(unpacked_name(gz_name));
    if dest.is_file() {
        return Ok(dest);
    }
    let url = format!("{HF_BASE}/{gz_name}");
    let tmp_gz = dir.join(format!("{gz_name}.part"));
    let tmp_out = dir.join(format!("{}.part", unpacked_name(gz_name)));

    let resp = https_agent()?
        .get(&url)
        .set("User-Agent", "transcriptico/0.1")
        .call()
        .map_err(|e| format!("download {gz_name}: {e}"))?;
    let total = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok());
    let mut reader = resp.into_reader();
    let mut file = File::create(&tmp_gz).map_err(|e| e.to_string())?;
    let mut buf = [0u8; 64 * 1024];
    let mut got = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        got += n as u64;
        progress(got, total);
    }
    drop(file);

    gunzip_file(&tmp_gz, &tmp_out)?;
    let _ = fs::remove_file(&tmp_gz);
    fs::rename(&tmp_out, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

fn gunzip_file(src: &Path, dest: &Path) -> Result<(), String> {
    let input = File::open(src).map_err(|e| e.to_string())?;
    let mut decoder = GzDecoder::new(input);
    let mut output = File::create(dest).map_err(|e| e.to_string())?;
    std::io::copy(&mut decoder, &mut output).map_err(|e| e.to_string())?;
    output.flush().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn tinylid_path() -> PathBuf {
    models_dir().join("tinylid.bin")
}
pub fn vad_path() -> PathBuf {
    models_dir().join("silero_vad.onnx")
}
pub fn para_path() -> PathBuf {
    models_dir().join("tinypar.tpar")
}
pub fn pack_path(pack: &str) -> PathBuf {
    models_dir().join(format!("{pack}.tzf"))
}
