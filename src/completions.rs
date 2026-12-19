use crate::cli::VERSION;

pub fn completions_command(args: &[String]) -> Result<i32, String> {
    let Some(shell) = args.first() else {
        return Err(
            "Oops! Which shell should I write completions for?\nTry `turtly completions bash`."
                .to_string(),
        );
    };
    if args.len() > 1 {
        return Err("Oops! `turtly completions` writes one shell script at a time.".to_string());
    }
    let script = match shell.as_str() {
        "bash" => bash_completion(),
        "zsh" => zsh_completion(),
        "fish" => fish_completion(),
        "powershell" => powershell_completion(),
        other => {
            return Err(format!(
                "Oops! I don't know the shell `{other}`.\nUse bash, zsh, fish, or powershell."
            ))
        }
    };
    print!("{script}");
    Ok(0)
}

pub fn man_command(args: &[String]) -> Result<i32, String> {
    if let Some(arg) = args.first() {
        return Err(format!(
            "Oops! I don't know the man option `{arg}`.\nRun `turtly man` without arguments."
        ));
    }
    print!("{}", man_page());
    Ok(0)
}

pub fn bash_completion() -> String {
    r#"_turtly() {
    local cur prev command commands files file
    cur="${COMP_WORDS[COMP_CWORD]}"
    prev="${COMP_WORDS[COMP_CWORD-1]}"
    command="${COMP_WORDS[1]}"
    commands="run check test lint lsp dap repl new install export info completions man --help --version --update"
    if [ "$COMP_CWORD" -eq 1 ]; then
        COMPREPLY=( $(compgen -W "$commands" -- "$cur") )
        files=$(compgen -f -X '!*.trtl' -- "$cur")
        if [ -n "$files" ]; then
            while IFS= read -r file; do
                COMPREPLY+=("$file")
            done <<< "$files"
        fi
        return
    fi
    case "$prev" in
        --format)
            COMPREPLY=( $(compgen -W "app zip tar.gz appimage deb rpm aur" -- "$cur") )
            return
            ;;
        --template)
            COMPREPLY=( $(compgen -W "console library app game" -- "$cur") )
            return
            ;;
        completions)
            COMPREPLY=( $(compgen -W "bash zsh fish powershell" -- "$cur") )
            return
            ;;
        --out|--icon|--file-icon)
            COMPREPLY=( $(compgen -f -- "$cur") )
            return
            ;;
    esac
    case "$command" in
        run)
            COMPREPLY=( $(compgen -W "--show-suppressed" -- "$cur") )
            ;;
        check)
            COMPREPLY=( $(compgen -W "--json" -- "$cur") )
            ;;
        test)
            if [[ "$cur" == -* ]]; then
                COMPREPLY=( $(compgen -W "--filter" -- "$cur") )
            else
                COMPREPLY=( $(compgen -f -- "$cur") )
            fi
            ;;
        lint)
            COMPREPLY=( $(compgen -W "--json --fix" -- "$cur") )
            ;;
        lsp|dap)
            COMPREPLY=( $(compgen -W "--stdio" -- "$cur") )
            ;;
        new)
            if [[ "$cur" == -* ]]; then
                COMPREPLY=( $(compgen -W "--template" -- "$cur") )
            else
                COMPREPLY=( $(compgen -d -- "$cur") )
            fi
            ;;
        export)
            if [[ "$cur" == -* ]]; then
                COMPREPLY=( $(compgen -W "--format --out --name --version --icon --file-icon --sign --no-input" -- "$cur") )
            else
                files=$(compgen -f -X '!*.trtl' -- "$cur")
                if [ -n "$files" ]; then
                    while IFS= read -r file; do
                        COMPREPLY+=("$file")
                    done <<< "$files"
                fi
            fi
            ;;
        info)
            files=$(compgen -f -- "$cur")
            if [ -n "$files" ]; then
                while IFS= read -r file; do
                    COMPREPLY+=("$file")
                done <<< "$files"
            fi
            ;;
        *)
            COMPREPLY=()
            ;;
    esac
}
complete -F _turtly turtly
"#
    .to_string()
}

pub fn zsh_completion() -> String {
    r#"#compdef turtly

_turtly() {
  local context state state_descr line
  typeset -A opt_args
  _arguments -C \
    '1:command:->command' \
    '*::argument:->argument'
  case $state in
    command)
      local -a commands
      commands=(
        'run:Run a Turtly source file'
        'check:Compile a source file without running it'
        'test:Run test functions in files or folders'
        'lint:Report style and unused-code warnings'
        'lsp:Start the language server on stdio'
        'dap:Start the debug adapter on stdio'
        'repl:Start an interactive session'
        'new:Create a project from a template'
        'install:Register the desktop file, MIME type, and icons'
        'export:Export a program as an app or package'
        'info:Show embedded app or source information'
        'completions:Print shell completion code'
        'man:Print the manual page'
        '--update:Update the installed runtime'
        '--version:Print the version'
        '--help:Show command help'
      )
      _describe 'command' commands
      _files -g '*.trtl'
      ;;
    argument)
      case $words[1] in
        completions)
          _values 'shell' bash zsh fish powershell
          ;;
        new)
          _arguments \
            '--template[project template]:template:(console library app game)' \
            '*:folder:_files -/'
          ;;
        export)
          _arguments \
            '--format[export format]:format:(app zip tar.gz appimage deb rpm aur)' \
            '--out[output path]:path:_files' \
            '--name[display name]:name:' \
            '--version[package version]:version:' \
            '--icon[app icon]:png:_files -g "*.png"' \
            '--file-icon[file icon]:png:_files -g "*.png"' \
            '--sign[signing identity]:identity:' \
            '--no-input[remove input permission]' \
            '*:source:_files -g "*.trtl"'
          ;;
        run|check|info)
          _arguments '*:file:_files -g "*.trtl"'
          ;;
        test|lint)
          _arguments '*:path:_files'
          ;;
        lsp|dap)
          _arguments '--stdio[use standard input and output]'
          ;;
      esac
      ;;
  esac
}

_turtly "$@"
"#
    .to_string()
}

pub fn fish_completion() -> String {
    r#"complete -c turtly -f
complete -c turtly -n '__fish_use_subcommand' -a run -d 'Run a Turtly source file'
complete -c turtly -n '__fish_use_subcommand' -a check -d 'Compile a source file without running it'
complete -c turtly -n '__fish_use_subcommand' -a test -d 'Run test functions in files or folders'
complete -c turtly -n '__fish_use_subcommand' -a lint -d 'Report style and unused-code warnings'
complete -c turtly -n '__fish_use_subcommand' -a lsp -d 'Start the language server on stdio'
complete -c turtly -n '__fish_use_subcommand' -a dap -d 'Start the debug adapter on stdio'
complete -c turtly -n '__fish_use_subcommand' -a repl -d 'Start an interactive session'
complete -c turtly -n '__fish_use_subcommand' -a new -d 'Create a project from a template'
complete -c turtly -n '__fish_use_subcommand' -a install -d 'Register desktop integration'
complete -c turtly -n '__fish_use_subcommand' -a export -d 'Export a program as an app or package'
complete -c turtly -n '__fish_use_subcommand' -a info -d 'Show embedded app or source information'
complete -c turtly -n '__fish_use_subcommand' -a completions -d 'Print shell completion code'
complete -c turtly -n '__fish_use_subcommand' -a man -d 'Print the manual page'
complete -c turtly -n '__fish_use_subcommand' -a --help -d 'Show command help'
complete -c turtly -n '__fish_use_subcommand' -a --version -d 'Print the version'
complete -c turtly -n '__fish_use_subcommand' -a --update -d 'Update the installed runtime'
complete -c turtly -n '__fish_seen_subcommand_from completions' -a 'bash zsh fish powershell'
complete -c turtly -n '__fish_seen_subcommand_from run check export info' -a '(__fish_complete_suffix .trtl)'
complete -c turtly -n '__fish_seen_subcommand_from run' -l show-suppressed -d 'Print suppressed errors'
complete -c turtly -n '__fish_seen_subcommand_from check' -l json -d 'Print JSON diagnostics'
complete -c turtly -n '__fish_seen_subcommand_from test' -l filter -r -d 'Select tests by name'
complete -c turtly -n '__fish_seen_subcommand_from lint' -l json -d 'Print JSON diagnostics'
complete -c turtly -n '__fish_seen_subcommand_from lint' -l fix -d 'Apply safe fixes'
complete -c turtly -n '__fish_seen_subcommand_from lsp dap' -l stdio -d 'Use standard input and output'
complete -c turtly -n '__fish_seen_subcommand_from new' -l template -xa 'console library app game' -d 'Project template'
complete -c turtly -n '__fish_seen_subcommand_from export' -l format -xa 'app zip tar.gz appimage deb rpm aur' -d 'Export format'
complete -c turtly -n '__fish_seen_subcommand_from export' -l out -r -d 'Output path'
complete -c turtly -n '__fish_seen_subcommand_from export' -l name -r -d 'Display name'
complete -c turtly -n '__fish_seen_subcommand_from export' -l version -r -d 'Package version'
complete -c turtly -n '__fish_seen_subcommand_from export' -l icon -r -d 'App icon PNG'
complete -c turtly -n '__fish_seen_subcommand_from export' -l file-icon -r -d 'File icon PNG'
complete -c turtly -n '__fish_seen_subcommand_from export' -l sign -r -d 'Signing identity'
complete -c turtly -n '__fish_seen_subcommand_from export' -l no-input -d 'Remove input permission'
"#
    .to_string()
}

pub fn powershell_completion() -> String {
    r#"Register-ArgumentCompleter -Native -CommandName turtly -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)
    $elements = $commandAst.CommandElements
    $command = if ($elements.Count -gt 1) { $elements[1].Extent.Text } else { '' }
    $previous = if ($elements.Count -gt 2) { $elements[$elements.Count - 2].Extent.Text } else { '' }
    if ($previous -eq '--format') {
        $choices = @('app', 'zip', 'tar.gz', 'appimage', 'deb', 'rpm', 'aur')
    } elseif ($previous -eq '--template') {
        $choices = @('console', 'library', 'app', 'game')
    } elseif ($command -eq 'completions') {
        $choices = @('bash', 'zsh', 'fish', 'powershell')
    } else {
        switch ($command) {
            '' { $choices = @('run', 'check', 'test', 'lint', 'lsp', 'dap', 'repl', 'new', 'install', 'export', 'info', 'completions', 'man', '--help', '--version', '--update') }
            'run' { $choices = @('--show-suppressed') }
            'check' { $choices = @('--json') }
            'test' { $choices = @('--filter') }
            'lint' { $choices = @('--json', '--fix') }
            'lsp' { $choices = @('--stdio') }
            'dap' { $choices = @('--stdio') }
            'new' { $choices = @('--template') }
            'export' { $choices = @('--format', '--out', '--name', '--version', '--icon', '--file-icon', '--sign', '--no-input') }
            default { $choices = @() }
        }
    }
    $choices | Where-Object { $_ -like "$wordToComplete*" } | ForEach-Object {
        [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_)
    }
}
"#
    .to_string()
}

pub fn man_page() -> String {
    format!(
        r#".TH TURTLY 1 "" "Turtly {version}" "User Commands"
.SH NAME
turtly \- friendly toolchain for the Turtly programming language
.SH SYNOPSIS
.B turtly
.RI [ command ]
.RI [ options ]
.br
.B turtly
.RI < file.trtl >
.SH DESCRIPTION
.B turtly
compiles and runs Turtly programs, runs tests, lints source files, exports
standalone apps and packages, and speaks the Language Server Protocol and Debug
Adapter Protocol over standard input and output.
.SH COMMANDS
.TP
.B run \fI<file.trtl>\fR [\fB\-\-show\-suppressed\fR]
Compile and run one program.
.TP
.B check \fI<file.trtl>\fR [\fB\-\-json\fR]
Compile without running and report diagnostics.
.TP
.B test [\fB\-\-filter\fR \fI<text>\fR] \fI<file.trtl|folder>...\fR
Discover and run top-level functions named \fBtest_...\fR.
.TP
.B lint [\fB\-\-json\fR] [\fB\-\-fix\fR] \fI<file.trtl|folder>...\fR
Report style and unused-code warnings and optionally apply safe fixes.
.TP
.B lsp [\fB\-\-stdio\fR]
Start the language server on standard input and output.
.TP
.B dap [\fB\-\-stdio\fR]
Start the debug adapter on standard input and output.
.TP
.B repl
Start an interactive session with persistent history.
.TP
.B new \fI<folder>\fR [\fB\-\-template\fR console|library|app|game]
Create a project from a template.
.TP
.B install
Register the Linux desktop entry, MIME type, icons, and launcher.
.TP
.B export \fI<file.trtl>\fR [options]
Export as \fBapp\fR, \fBzip\fR, \fBtar.gz\fR, \fBappimage\fR, \fBdeb\fR,
\fBrpm\fR, or \fBaur\fR. Use \fB\-\-format\fR, \fB\-\-out\fR, \fB\-\-name\fR,
\fB\-\-version\fR, \fB\-\-icon\fR, \fB\-\-file-icon\fR, \fB\-\-sign\fR, and
\fB\-\-no-input\fR.
.TP
.B info \fI<file>\fR
Show embedded app metadata or source information.
.TP
.B completions bash|zsh|fish|powershell
Print a shell completion script on standard output.
.TP
.B man
Print this manual page in roff format.
.TP
.B \-\-update
Check the release manifest and replace the installed runtime when newer.
.TP
.B \-\-version
Print the version.
.TP
.B \-\-help
Print command help.
.SH FILES
.TP
.I turtly.toml
Optional project metadata and permissions beside a program.
.TP
.I ~/.local/share/turtly/repl_history
Persistent REPL history, or the path in \fBTURTLY_REPL_HISTORY\fR.
.SH ENVIRONMENT
.TP
.B TURTLY_SHOW_SUPPRESSED
Set to \fB1\fR to print errors caught by \fBsuppress\fR.
.TP
.B TURTLY_REPL_HISTORY
Override the REPL history path.
.SH EXIT STATUS
.B 0
for success,
.B 1
for a compile or runtime error, failing tests, or diagnostics, and
.B 2
for a command-line usage error.
.SH SEE ALSO
Documentation and limitations are distributed with Turtly at
https://github.com/ennouhiadam/Turtly.
"#,
        version = VERSION
    )
}
