use std::fs;
use std::path::Path;

#[test]
fn neovim_package_starts_the_language_server() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let package = root.join("editors/neovim");
    let lua = fs::read_to_string(package.join("lua/turtly/init.lua"))
        .expect("neovim package should include init.lua");
    for expected in [
        "turtly",
        "lsp",
        "--stdio",
        "vim.lsp.start",
        "vim.filetype.add",
        "FileType",
        "turtly.toml",
    ] {
        assert!(
            lua.contains(expected),
            "neovim init.lua is missing {expected}"
        );
    }
    let detect = fs::read_to_string(package.join("ftdetect/turtly.vim"))
        .expect("neovim package should include filetype detection");
    assert!(detect.contains("*.trtl"));
    assert!(detect.contains("setfiletype turtly"));
    let readme = fs::read_to_string(package.join("readme.md")).unwrap();
    assert!(readme.contains("turtly lsp --stdio"));
    assert!(readme.contains("require(\"turtly\").setup()"));
    assert!(package.join("changelog.md").is_file());
}

#[test]
fn jetbrains_skeleton_has_plugin_metadata_and_lsp4ij_notes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let package = root.join("editors/jetbrains");
    let plugin = fs::read_to_string(package.join("src/main/resources/META-INF/plugin.xml"))
        .expect("jetbrains skeleton should include plugin.xml");
    for expected in [
        "<idea-plugin>",
        "<id>uno.wisp.turtly</id>",
        "<name>Turtly</name>",
        "<vendor",
        "<depends>",
    ] {
        assert!(
            plugin.contains(expected),
            "plugin.xml is missing {expected}"
        );
    }
    let readme = fs::read_to_string(package.join("readme.md")).unwrap();
    assert!(readme.contains("LSP4IJ"));
    assert!(readme.contains("turtly lsp --stdio"));
    assert!(readme.contains("*.trtl"));
    assert!(package.join("changelog.md").is_file());
}

#[test]
fn zed_package_has_language_configuration_and_server_settings() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let package = root.join("editors/zed");
    let extension = fs::read_to_string(package.join("extension.toml")).unwrap();
    for expected in ["id = \"turtly\"", "name = \"Turtly\"", "schema_version = 1"] {
        assert!(
            extension.contains(expected),
            "extension.toml is missing {expected}"
        );
    }
    let config = fs::read_to_string(package.join("languages/turtly/config.toml")).unwrap();
    for expected in [
        "name = \"Turtly\"",
        "grammar = \"turtly\"",
        "path_suffixes = [\"trtl\"]",
        "brackets = [",
    ] {
        assert!(
            config.contains(expected),
            "Zed language config is missing {expected}"
        );
    }
    assert!(package.join("languages/turtly/highlights.scm").is_file());
    let readme = fs::read_to_string(package.join("readme.md")).unwrap();
    assert!(readme.contains("turtly lsp"));
    assert!(readme.contains("tree-sitter"));
    assert!(package.join("changelog.md").is_file());
}

#[test]
fn sublime_package_defines_turtly_syntax_and_lsp_settings() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let package = root.join("editors/sublime");
    let syntax = fs::read_to_string(package.join("Turtly.sublime-syntax"))
        .expect("sublime package should include a syntax definition");
    for expected in [
        "%YAML 1.2",
        "name: Turtly",
        "  - trtl",
        "scope: source.turtly",
        "push: comment",
        "pop: true",
        "meta_scope: comment.block.turtly",
    ] {
        assert!(
            syntax.contains(expected),
            "Sublime syntax is missing {expected}"
        );
    }
    assert!(syntax.contains("- match: '//'"));
    let readme = fs::read_to_string(package.join("readme.md")).unwrap();
    assert!(readme.contains("turtly lsp --stdio"));
    assert!(readme.contains("source.turtly"));
    assert!(package.join("changelog.md").is_file());
}
