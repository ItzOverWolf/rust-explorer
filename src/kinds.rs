//! What kind of thing a file is, judged by its extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Folder,
    Image,
    Video,
    Audio,
    Document,
    Code,
    Archive,
    App,
    Font,
    Model,
    Other,
}

pub fn ext_of(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 => &name[i + 1..],
        _ => "",
    }
}

pub fn kind_of(name: &str, is_dir: bool) -> Kind {
    if is_dir {
        return Kind::Folder;
    }
    kind_of_ext(&ext_of(name).to_ascii_lowercase())
}

/// `ext` must be lower case.
pub fn kind_of_ext(ext: &str) -> Kind {
    match ext {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "svg" | "tif" | "tiff" | "heic" | "avif" | "psd"
        | "raw" | "cr2" | "nef" | "tga" | "dds" | "xcf" | "kra" | "jfif" => Kind::Image,
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "flv" | "m4v" | "mpg" | "mpeg" | "3gp" | "mts" => Kind::Video,
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "wma" | "opus" | "mid" | "midi" | "aiff" => Kind::Audio,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "rtf" | "odt" | "ods" | "odp" | "csv"
        | "epub" | "md" | "log" | "one" => Kind::Document,
        "rs" | "py" | "js" | "mjs" | "cjs" | "ts" | "jsx" | "tsx" | "c" | "h" | "cpp" | "cc" | "hpp" | "cs" | "java"
        | "kt" | "kts" | "go" | "rb" | "php" | "swift" | "dart" | "lua" | "html" | "htm" | "css" | "scss" | "sass"
        | "less" | "json" | "jsonc" | "yaml" | "yml" | "toml" | "xml" | "sql" | "sh" | "bash" | "ps1" | "psm1"
        | "bat" | "cmd" | "vue" | "svelte" | "astro" | "zig" | "asm" | "r" | "jl" | "ex" | "exs" | "hs" | "scala"
        | "pl" | "gradle" | "cmake" | "ini" | "cfg" | "conf" | "env" | "lock" | "gitignore" | "dockerfile" | "wgsl"
        | "glsl" | "hlsl" | "mcfunction" | "mcmeta" | "ipynb" | "vb" | "fs" | "gd" => Kind::Code,
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "zst" | "iso" | "cab" | "jar" | "mrpack" | "mcpack" => {
            Kind::Archive
        }
        "exe" | "msi" | "msix" | "appx" | "lnk" | "url" | "apk" | "scr" | "com" => Kind::App,
        "ttf" | "otf" | "woff" | "woff2" | "ttc" | "fon" => Kind::Font,
        "obj" | "fbx" | "blend" | "stl" | "gltf" | "glb" | "3mf" | "dae" | "bbmodel" | "step" => Kind::Model,
        _ => Kind::Other,
    }
}

pub fn kind_named(s: &str) -> Option<Kind> {
    Some(match s {
        "folder" | "folders" | "dir" => Kind::Folder,
        "image" | "images" | "picture" | "pictures" | "photo" | "photos" => Kind::Image,
        "video" | "videos" => Kind::Video,
        "audio" | "music" | "sound" => Kind::Audio,
        "document" | "documents" | "doc" | "docs" => Kind::Document,
        "code" => Kind::Code,
        "archive" | "archives" | "zip" | "zips" => Kind::Archive,
        "app" | "apps" | "program" | "programs" => Kind::App,
        "font" | "fonts" => Kind::Font,
        "3d" | "model" | "models" => Kind::Model,
        _ => return None,
    })
}
