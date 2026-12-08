use std::path::Path;

/// Bake the Supabase endpoint + anon key from the repo-root `.env` into the
/// binary as *defaults*. The anon key is public by design (RLS protects the
/// data) and users can override it at runtime in Settings.
fn load_env_defaults() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let env_path = manifest.parent().unwrap_or(manifest).join(".env");
    println!("cargo:rerun-if-changed={}", env_path.display());

    let Ok(contents) = std::fs::read_to_string(&env_path) else {
        return;
    };

    for line in contents.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim().trim_matches('"').trim_matches('\'');
        match key {
            "VITE_SUPABASE_URL" => println!("cargo:rustc-env=OMNIDESK_SUPABASE_URL={value}"),
            "VITE_SUPABASE_ANON_KEY" => {
                println!("cargo:rustc-env=OMNIDESK_SUPABASE_ANON_KEY={value}")
            }
            _ => {}
        }
    }
}

fn main() {
    // Public releases must not embed credentials. Set OMNIDESK_SKIP_EMBED=1
    // to produce a binary without baked-in Supabase defaults.
    println!("cargo:rerun-if-env-changed=OMNIDESK_SKIP_EMBED");
    if std::env::var("OMNIDESK_SKIP_EMBED").as_deref() == Ok("1") {
        tauri_build::build();
        return;
    }

    load_env_defaults();
    tauri_build::build();
}
