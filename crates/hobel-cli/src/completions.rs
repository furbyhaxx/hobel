//! Shell completion scripts for `hobel` and `cargo hobel` (`hobel completions <shell>`).

use crate::CliError;
use crate::args::ShellKind;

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
    local cmds="create run build install devices emulators logs test check audit doctor clean screenshot review inspect preview skill completions help version"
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
        preview)
            COMPREPLY=( $(compgen -W "--snapshot --size --tree --state --entry --host -p --port --theme --dark --light --viewport --frameless --title --answers --widgets --player --player-manifest --player-dir --desktop --open --catalog --rebuild-player --bundles-only --json --emit-bundle --no-watch --help" -- "$cur") )
            ;;
        version|--version|-V)
            COMPREPLY=( $(compgen -W "--json" -- "$cur") )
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
        review)
            COMPREPLY=( $(compgen -W "--scenes --devices --themes -o --out --strict --json --exe -p --package --bin --example -F --features --no-default-features --flavor --manifest-path --help" -- "$cur") )
            ;;
        screenshot)
            COMPREPLY=( $(compgen -W "-o --out --scene --size --tree --script -d --device --socket --port --token -p --package --bin --example -F --features --manifest-path --help" -- "$cur") )
            ;;
        inspect)
            COMPREPLY=( $(compgen -W "--socket -d --device --port --token --ui --snapshot --pick --frames --record --gestures --highlight --hover --motion-scale --duration-ms --screenshot --snap --crop --burst --cols --gap --query --tap --double-tap --tap-text --tap-role --swipe --steps --scroll --type --key --action --target --value --settle --settle-ms --script --help" -- "$cur") )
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
        'review:Render and lint scenes across devices and themes'
        'inspect:Query a compatible local inspector socket'
        'preview:Serve live GPU UI preview from TSX/JSX scripts'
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
        review)
            _arguments '--scenes[Scenes]:names:' '--devices[Devices]:devices:' '--themes[Themes]:themes:' \
                '(-o --out)'{-o,--out}'[Output directory]:dir:_files -/' '--strict[Fail on warnings]' '--json[Print JSON]' '--exe[Built app]:file:_files' \
                '(-p --package)'{-p,--package}'[Package]:name:' '--bin[Binary]:name:' '--example[Example]:name:' \
                '(-F --features)'{-F,--features}'[Features]:list:' '--no-default-features[Disable default features]' '--flavor[Flavor]:name:' '--manifest-path[Cargo manifest]:file:_files'
            ;;
        screenshot)
            _arguments '(-o --out)'{-o,--out}'[Output PNG]:file:_files' '(-d --device)'{-d,--device}'[Android serial or iOS device ID]:device:' '--socket[Socket path or loopback port]:path or port:' '--port[Remote inspector port]:port:' '--token[Inspector token]:token:' '--scene[Headless scene]:scene:' '--size[Headless size]:WxH:' '--tree[Dump the headless tree]' '--script[Headless script]:file:_files'
            ;;
        inspect)
            _arguments \
                '--socket[Socket path or loopback port]:path or port:' '(-d --device)'{-d,--device}'[Android serial or iOS device ID]:device:' '--port[Remote inspector port]:port:' '--token[Inspector token]:token:' \
                '--ui[Open native inspector]' '--snapshot[Read tree]' '--pick[Pick point]:x,y:' '--frames[Read frame timings or set burst limit]::count:' '--record[Record timings]:frames:' \
                '--gestures[Record gesture decisions]' \
                '--highlight[Highlight key]:key:' '--hover[Hover key]:key:' '--motion-scale[Set motion scale]:scale:' '--duration-ms[Duration in milliseconds]:milliseconds:' \
                '(--screenshot --snap)'{--screenshot,--snap}'[Save live PNG]:file:_files' '--crop[Crop in logical points]:x,y,w,h:' '--burst[Save a contact sheet or frame directory]:output:_files' '--cols[Strip columns]:cols:' '--gap[Strip gutter]:pixels:' \
                '--query[Find elements]:selector:' '*--tap[Tap target]:target:' '*--double-tap[Double-tap target]:target:' '*--tap-text[Tap matching text]:text:' '*--tap-role[Tap matching role]:role:' '*--swipe[Swipe]:x1,y1,x2,y2:' '--steps[Swipe steps]:steps:' \
                '*--scroll[Scroll at a point]:x,y,dx,dy:' '*--type[Type into focused element]:text:' '*--key[Press key combination]:combo:' \
                '*--action[Invoke accessibility action]:action:(click focus blur set_value increment decrement scroll_into_view expand collapse)' '*--target[Accessibility action selector]:selector:' '*--value[Value for set_value]:value:' \
                '--settle[Wait for idle]::timeout ms:' '--settle-ms[Wait for idle]:timeout ms:' '*--script[Run a JSON flow]:file:_files'
            ;;
        preview)
            _arguments '--snapshot[Write native PNGs]:dir:_files -/' '*--size[WxH@dpr]:size:' '--tree[Include element tree]' '--state[Named screen state]:state:' '--entry[Entry script]:file:_files' '--host[Bind host]:host:' '(-p --port)'{-p,--port}'[HTTP port]:port:' '--theme[Theme]:theme:(kit opencode fluent islands islands-navy islands-slate)' '--dark[Force dark mode]' '--light[Force light mode]' '--viewport[Viewport]:mode:(desktop phone split)' '--frameless[Hide toolbar]' '--title[Page title]:title:' '--answers[JSONL answers path]:file:_files' '*--widgets[Custom TSX widget module]:file:_files' '--player[Custom Rust player crate]:pkg:' '--player-manifest[Player Cargo.toml]:file:_files' '--player-dir[Prebuilt WASM player dir]:dir:_files -/' '--desktop[Run native desktop window]' '--open[Open browser]' '--catalog[Print JSON widget catalog]' '--rebuild-player[Force WASM player rebuild]' '--bundles-only[Serve bundles without a player]' '--json[Print JSON events]' '--emit-bundle[Write one bundle]:file:_files' '--no-watch[Disable watcher]'
            ;;
        version|--version|-V)
            _arguments '--json[Print full revision and bundle format]'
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

const FISH_COMPLETIONS: &str = r#"set -l __hobel_cmds create run build install devices emulators logs test check audit doctor clean screenshot review inspect preview skill completions help version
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
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "screenshot" -d "Render a headless or live PNG"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "review" -d "Render and lint scenes across devices and themes"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "inspect" -d "Inspect, capture, or drive a running debug app"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "preview" -d "Serve live GPU UI preview from TSX/JSX scripts"
complete -c hobel -n "__fish_seen_subcommand_from preview" -l bundles-only -l json -l no-watch
complete -c hobel -n "__fish_seen_subcommand_from preview" -l emit-bundle -r
complete -c hobel -n "__fish_seen_subcommand_from preview" -l snapshot -l size -l state -r
complete -c hobel -n "__fish_seen_subcommand_from preview" -l tree
complete -c hobel -n "__fish_seen_subcommand_from version --version -V" -l json
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "skill" -d "List or install bundled Hobel Agent Skills"
complete -c hobel -n "not __fish_seen_subcommand_from $__hobel_cmds" -a "completions" -d "Print shell completions"
complete -c hobel -n "__fish_seen_subcommand_from skill" -a "list install"
complete -c hobel -n "__fish_seen_subcommand_from build" -a "desktop web apk aab macos ios ipa"
complete -c hobel -n "__fish_seen_subcommand_from completions" -a "bash zsh fish powershell"
complete -c hobel -n "__fish_seen_subcommand_from run" -s d -l device -a "desktop web android ios"
complete -c hobel -n "__fish_seen_subcommand_from review" -s o -l out -r
complete -c hobel -n "__fish_seen_subcommand_from review" -s p -l package -r
complete -c hobel -n "__fish_seen_subcommand_from review" -s F -l features -r
for opt in scenes devices themes exe bin example flavor manifest-path
    complete -c hobel -n "__fish_seen_subcommand_from review" -l $opt -r
end
for opt in strict json no-default-features
    complete -c hobel -n "__fish_seen_subcommand_from review" -l $opt
end
complete -c hobel -n "__fish_seen_subcommand_from screenshot" -s o -l out -r
complete -c hobel -n "__fish_seen_subcommand_from screenshot" -s d -l device -r
complete -c hobel -n "__fish_seen_subcommand_from screenshot" -l socket -r
complete -c hobel -n "__fish_seen_subcommand_from screenshot" -l port -r
complete -c hobel -n "__fish_seen_subcommand_from screenshot" -l token -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l socket -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -s d -l device -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l port -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l token -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l ui
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l snapshot
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l pick -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l frames
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l record -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l gestures -d "Record gesture decisions"
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l highlight -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l hover -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l motion-scale -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l duration-ms -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l screenshot -l snap -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l crop -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l burst -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l cols -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l gap -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l query -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l tap -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l double-tap -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l tap-text -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l tap-role -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l swipe -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l steps -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l scroll -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l type -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l key -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l action -r -a "click focus blur set_value increment decrement scroll_into_view expand collapse"
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l target -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l value -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l settle
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l settle-ms -r
complete -c hobel -n "__fish_seen_subcommand_from inspect" -l script -r
"#;

const PWSH_COMPLETIONS: &str = r#"Register-ArgumentCompleter -Native -CommandName hobel,cargo-hobel -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)
    $cmds = @('create','run','build','install','devices','emulators','logs','test','check','audit','doctor','clean','screenshot','review','inspect','preview','skill','completions','help','version')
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
        'review' {
            @('--scenes','--devices','--themes','-o','--out','--strict','--json','--exe','-p','--package','--bin','--example','-F','--features','--no-default-features','--flavor','--manifest-path','--help') | Where-Object { $_ -like "$wordToComplete*" }
        }
        'screenshot' {
            @('-o','--out','-d','--device','--socket','--port','--token','--scene','--size','--tree','--script','--help') | Where-Object { $_ -like "$wordToComplete*" }
        }
        'inspect' {
            @('--socket','-d','--device','--port','--token','--ui','--snapshot','--pick','--frames','--record','--gestures','--highlight','--hover','--motion-scale','--duration-ms','--screenshot','--snap','--crop','--burst','--cols','--gap','--query','--tap','--double-tap','--tap-text','--tap-role','--swipe','--steps','--scroll','--type','--key','--action','--target','--value','--settle','--settle-ms','--script','--help') | Where-Object { $_ -like "$wordToComplete*" }
        }
        'preview' {
            @('--snapshot','--size','--state','--tree','--entry','--host','-p','--port','--theme','--dark','--light','--viewport','--frameless','--title','--answers','--widgets','--player','--player-manifest','--player-dir','--desktop','--open','--catalog','--rebuild-player','--bundles-only','--json','--emit-bundle','--no-watch','--help') | Where-Object { $_ -like "$wordToComplete*" }
        }
        { $_ -in 'version','--version','-V' } {
            '--json' | Where-Object { $_ -like "$wordToComplete*" }
        }
        'skill' {
            @('list','install','--dir','--global','--only','--claude-symlink','--help') | Where-Object { $_ -like "$wordToComplete*" }
        }
    }
}
"#;
