//! Shell completion scripts for `hobel` and `cargo hobel` (`hobel completions <shell>`).

use crate::args::ShellKind;
use crate::CliError;

pub fn run(shell: ShellKind) -> Result<(), CliError> {
    print!("{}", completion_script(shell));
    Ok(())
}

pub fn completion_script(shell: ShellKind) -> &'static str {
    match shell {
        ShellKind::Bash => BASH_COMPLETIONS,
        ShellKind::Zsh => ZSH_COMPLETIONS,
        ShellKind::Fish => FISH_COMPLETIONS,
        ShellKind::Powershell => PWSH_COMPLETIONS,
    }
}

const BASH_COMPLETIONS: &str = r#"_hobel_complete() {
    local cur prev words cword
    COMPREPLY=()
    cur="${COMP_WORDS[COMP_CWORD]}"
    prev="${COMP_WORDS[COMP_CWORD-1]}"
    local cmds="create run build install devices emulators logs test check audit doctor clean screenshot inspect skill completions help version"
    local offset=1
    if [[ "${COMP_WORDS[0]}" == *cargo* && "${COMP_WORDS[1]}" == "hobel" ]]; then
        offset=2
    fi
    if [[ $COMP_CWORD -eq $offset ]]; then
        COMPREPLY=( $(compgen -W "$cmds" -- "$cur") )
        return 0
    fi
    local subcmd="${COMP_WORDS[$offset]}"
    case "$subcmd" in
        build)
            if [[ $COMP_CWORD -eq $((offset + 1)) ]]; then
                COMPREPLY=( $(compgen -W "desktop web apk aab macos ios ipa" -- "$cur") )
                return 0
            fi
            COMPREPLY=( $(compgen -W "--release --debug --perf --profile --flavor --build-name --build-number --define --abi --opt --out -p --package --bin --example -F --features --no-default-features -j --jobs --target-dir --manifest-path --help" -- "$cur") )
            ;;
        run)
            if [[ "$prev" == "-d" || "$prev" == "--device" ]]; then
                COMPREPLY=( $(compgen -W "desktop web android ios" -- "$cur") )
                return 0
            fi
            COMPREPLY=( $(compgen -W "-d --device --hot --restart --mode --mobile --release --debug --perf --profile --flavor --define --port --web-port --open --patch --interactive --no-interactive -p --package --bin -F --features --no-default-features -j --jobs --target-dir --manifest-path --help" -- "$cur") )
            ;;
        create)
            COMPREPLY=( $(compgen -W "--name --platforms --app-id --rev --git --path --force --no-git --no-lockfile --with-skill --help" -- "$cur") )
            ;;
        skill)
            if [[ $COMP_CWORD -eq $((offset + 1)) ]]; then
                COMPREPLY=( $(compgen -W "list install" -- "$cur") )
                return 0
            fi
            COMPREPLY=( $(compgen -W "--dir --global --only --claude-symlink --help" -- "$cur") )
            ;;
        completions)
            COMPREPLY=( $(compgen -W "bash zsh fish powershell" -- "$cur") )
            ;;
        doctor)
            COMPREPLY=( $(compgen -W "--android --web --ios --manifest-path --hobel-manifest --help" -- "$cur") )
            ;;
        check)
            COMPREPLY=( $(compgen -W "--pins-only --audit --lock --hobel-manifest --wasm-bindgen-cli --manifest-path --help" -- "$cur") )
            ;;
        screenshot)
            COMPREPLY=( $(compgen -W "-o --out --scene --size --tree --script -p --package --bin --example -F --features --manifest-path --help" -- "$cur") )
            ;;
        inspect)
            COMPREPLY=( $(compgen -W "--socket -d --device --port --token --snapshot --pick --frames --record --highlight --hover --motion-scale --duration-ms --help" -- "$cur") )
            ;;
        *)
            COMPREPLY=( $(compgen -W "--help" -- "$cur") )
            ;;
    esac
}
complete -F _hobel_complete hobel
complete -F _hobel_complete cargo-hobel
"#;

const ZSH_COMPLETIONS: &str = r#"#compdef hobel cargo-hobel

_hobel() {
    local -a commands build_targets shells
    commands=(
        'create:Create a new Hobel project'
        'run:Run the app on desktop, web, Android, or iOS'
        'build:Build a release or debug artifact (desktop, web, apk, aab, macos, ios, ipa)'
        'install:Install a built app onto a target device or ~/Applications'
        'devices:List connected and available target devices'
        'emulators:List or launch Android AVDs and iOS Simulators'
        'logs:Stream device logs'
        'test:Run Cargo tests with strict Hobel checks'
        'check:Verify Hobel rev/patch pins and run cargo check'
        'audit:Run static performance checks over Rust sources'
        'doctor:Diagnose Rust, dx, web, Android, and iOS toolchains'
        'clean:Clean Cargo and Hobel build staging directories'
        'screenshot:Render a headless PNG screenshot or dump the element tree'
        'inspect:Query a compatible local inspector socket'
        'skill:List or install bundled Hobel Agent Skills'
        'completions:Generate shell completion scripts'
        'help:Show help for a command'
        'version:Show version and pinned Hobel revision'
    )
    build_targets=(desktop web apk aab macos ios ipa)
    shells=(bash zsh fish powershell)

    if (( CURRENT == 2 )); then
        _describe 'command' commands
        return
    fi

    case "${words[2]}" in
        build)
            if (( CURRENT == 3 )); then
                _describe 'target' build_targets
            else
                _arguments \
                    '--release[Build optimized release]' \
                    '--debug[Build debug profile]' \
                    '--perf[Build perf profile]' \
                    '--profile[Custom Cargo profile]:profile:' \
                    '--flavor[Hobel.toml flavor]:flavor:' \
                    '--build-name[Override semantic version]:version:' \
                    '--build-number[Override integer build number]:num:' \
                    '*--define[Compile-time HOBEL_DEFINE_<KEY>]:kv:' \
                    '--abi[Android ABI]:abi:(arm64-v8a x86_64 all)' \
                    '--opt[Run wasm-opt -Oz]' \
                    '--out[Output directory]:dir:_files -/' \
                    '-p[Cargo package]:pkg:' \
                    '--bin[Binary target]:bin:' \
                    '--example[Example target]:example:' \
                    '*-F[Cargo features]:features:'
            fi
            ;;
        run)
            _arguments \
                '-d[Target device]:device:(desktop web android ios)' \
                '--hot[Require guarded live hot patching]' \
                '--restart[Use watch-and-restart loop]' \
                '--mode[Dev mode]:mode:(auto hot restart)' \
                '--mobile[Mobile preview preset]:preset:(phone tablet)' \
                '--open[Open browser for -d web]' \
                '--flavor[Hobel.toml flavor]:flavor:' \
                '*--define[Compile-time HOBEL_DEFINE_<KEY>]:kv:'
            ;;
        inspect)
            _arguments '--socket[Socket path or loopback port]:path or port:' '(-d --device)'{-d,--device}'[Android serial or iOS device ID]:device:' '--port[Remote inspector port]:port:' '--token[Inspector token]:token:' '--snapshot[Read tree]' '--pick[Pick point]:x,y:' '--frames[Read recorded frames]' '--record[Record frames]:frames:' '--highlight[Highlight key]:key:' '--hover[Hover key]:key:' '--motion-scale[Set motion scale]:scale:' '--duration-ms[Hold duration in milliseconds]:milliseconds:'
            ;;
        skill)
            if (( CURRENT == 3 )); then
                local -a skill_cmds
                skill_cmds=('list:List embedded Hobel skills' 'install:Install embedded Hobel skills')
                _describe 'skill command' skill_cmds
            else
                _arguments '--dir[Target directory]:dir:_files -/' '--global[Install into ~/.agents/skills]' '--only[Comma-separated skill names]:skills:' '--claude-symlink[Create .claude/skills symlink]'
            fi
            ;;
        completions)
            _describe 'shell' shells
            ;;
    esac
}

_hobel "$@"
"#;

const FISH_COMPLETIONS: &str = r#"set -l __hobel_cmds create run build install devices emulators logs test check audit doctor clean screenshot inspect skill completions help version
complete -c hobel -f
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "create" -d "Create a new Hobel project"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "run" -d "Run app on desktop, web, Android, or iOS"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "build" -d "Build desktop, web, apk, aab, macos, ios, or ipa"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "install" -d "Install built artifact on device"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "devices" -d "List available targets"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "emulators" -d "List or launch emulators"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "logs" -d "Stream device logs"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "test" -d "Run tests with Hobel checks"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "check" -d "Verify Hobel pins and cargo check"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "audit" -d "Run static performance heuristics"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "doctor" -d "Diagnose local toolchains"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "clean" -d "Clean Cargo and Hobel build outputs"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "screenshot" -d "Render headless PNG or dump element tree"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "inspect" -d "Query a running desktop or mobile debug app"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "skill" -d "List or install bundled Hobel Agent Skills"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "completions" -d "Print shell completions"
complete -c hobel -n "__fish_seen_subcommand_from skill" -a "list install"
complete -c hobel -n "__fish_seen_subcommand_from build" -a "desktop web apk aab macos ios ipa"
complete -c hobel -n "__fish_seen_subcommand_from completions" -a "bash zsh fish powershell"
complete -c hobel -n "__fish_seen_subcommand_from run" -s d -l device -a "desktop web android ios"
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l socket -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -s d -l device -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l port -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l token -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l snapshot
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l pick -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l frames
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l record -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l highlight -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l hover -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l motion-scale -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l duration-ms -r
"#;

const PWSH_COMPLETIONS: &str = r#"Register-ArgumentCompleter -Native -CommandName hobel,cargo-hobel -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)
    $cmds = @('create','run','build','install','devices','emulators','logs','test','check','audit','doctor','clean','screenshot','inspect','skill','completions','help','version')
    $tokens = $commandAst.CommandElements | ForEach-Object { $_.ToString() }
    $idx = if ($tokens.Count -gt 1 -and $tokens[1] -eq 'hobel') { 2 } else { 1 }
    if ($tokens.Count -le ($idx + 1)) {
        $cmds | Where-Object { $_ -like "$wordToComplete*" } | ForEach-Object {
            [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_)
        }
        return
    }
    switch ($tokens[$idx]) {
        'build' {
            @('desktop','web','apk','aab','macos','ios','ipa') | Where-Object { $_ -like "$wordToComplete*" }
        }
        'completions' {
            @('bash','zsh','fish','powershell') | Where-Object { $_ -like "$wordToComplete*" }
        }
        'inspect' {
            @('--socket','-d','--device','--port','--token','--snapshot','--pick','--frames','--record','--highlight','--hover','--motion-scale','--duration-ms','--help') | Where-Object { $_ -like "$wordToComplete*" }
        }
        'skill' {
            @('list','install','--dir','--global','--only','--claude-symlink','--help') | Where-Object { $_ -like "$wordToComplete*" }
        }
    }
}
"#;
