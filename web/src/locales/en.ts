import type pt from './pt'

const en: typeof pt = {
  nav: { top: 'Back to top', sections: 'Page sections', how: 'How it works', shots: 'Screenshots', features: 'Features', compare: 'Compare', install: 'Install', github: 'GitHub', theme: 'Toggle theme', lang: 'Change language' },
  hero: {
    title: 'Midnight Commander, rewritten in Rust.',
    sub: 'A two-pane file manager, now with a graphical interface. F1–F10 keys, SCP/SSH and three visual styles. Free, open source, for macOS, Linux and Windows.',
    download: { mac: 'Download for macOS', linux: 'Download for Linux', windows: 'Download for Windows', other: 'Download' },
    source: 'View on GitHub',
    alt: 'Midnight Rust Commander showing two panes side by side in the native dark style',
    platforms: 'macOS · Linux · Windows',
    badge: 'Rust · GPL-3.0',
  },
  how: {
    title: 'How it works',
    lead: 'A rewrite of Midnight Commander, the classic C terminal tool. The idea is unchanged: two panes, keyboard in command. Everything else is new: one Rust binary with a native graphical interface instead of ncurses.',
    steps: [
      { t: 'Two panes, keyboard first', d: 'Browse, mark with Insert, + and *, and use F5 and F6 to copy and move between panes. The mouse works too: drag from one side to the other.' },
      { t: 'Heavy work in the background', d: 'Copy, move, delete and compress run on threads, with progress, speed, pause and conflict resolution. The interface never freezes.' },
      { t: 'SSH without a library', d: 'Remote access uses your system’s own ssh and scp and reads your ~/.ssh/config. The server shows up in a pane, like a local folder.' },
    ],
  },
  shots: { title: 'Screenshots', lead: 'Real captures of the app.', one: 'File menu open: every action shows its keyboard shortcut beside it.', alt: 'Midnight Rust Commander panes' },
  features: {
    title: 'Features',
    items: [
      { t: 'Three visual styles', d: 'Modern with a sidebar (default), Native dark, and Classic in terminal blue.' },
      { t: 'Full F1–F10 bar', d: 'Help, user menu, text and hex viewer, editor, copy, move, new folder, delete, menu and quit.' },
      { t: 'Advanced selection', d: 'Insert, Space, Shift+click, Cmd/Ctrl+click, + and - by pattern, * to invert. Works with external keyboards on the Mac.' },
      { t: 'ZIP and TAR.GZ', d: 'Compress and extract without leaving the panes.' },
      { t: 'SCP / SSH', d: 'Saved profiles, key or password, remote editing and transfers between your machine and the server.' },
      { t: 'Tools', d: 'File search, bookmarks, folder compare, chmod, symlinks, a command line with history and a new-version notice.' },
    ],
  },
  compare: {
    title: 'Compare',
    lead: 'Against the original Midnight Commander and the file manager that ships with your OS.',
    cols: ['Midnight Rust Commander', 'Midnight Commander', 'Finder / Explorer'],
    rows: [
      ['Graphical interface', 'Yes', 'No, terminal', 'Yes'],
      ['Two panes and F1–F10', 'Yes', 'Yes', 'No'],
      ['Built-in SCP/SSH', 'Yes', 'Yes', 'No'],
      ['macOS, Linux and Windows', 'Yes', 'Unix', 'One per OS'],
      ['Open source', 'GPL-3.0', 'GPL', 'No'],
    ],
  },
  install: {
    title: 'Install',
    lead: 'Download the macOS installer, the Linux .deb or the Windows .zip from the releases page. Or build with Rust.',
    mac: 'macOS',
    macD: 'Choose Apple Silicon (M1 or newer) or Intel. Open the .pkg, follow the installer prompts, then open Midnight Rust Commander from Applications.',
    macHelp: 'Did macOS block the installer or the app?',
    macTrust: 'Only continue if you verified that the file came from the official releases or built it yourself. Stop if macOS reports malware or a damaged file.',
    macSettings: 'Gatekeeper may block unsigned files. After trying to open the file, go to System Settings → Privacy & Security. Find the notice about Midnight Rust Commander and click Open Anyway.',
    macTerminal: 'For the .pkg, you can also use Terminal. Adjust the filename in ~/Downloads to match the version you downloaded. On Intel Macs, replace arm64 with intel.',
    macRemove: 'Remove the quarantine attribute from this installer only.',
    macCheck: 'Check that com.apple.quarantine is absent from the list of attributes.',
    macOpen: 'Open the installer.',
    macCombined: 'Single command to remove the quarantine attribute and open the installer:',
    linux: 'Linux',
    linuxD: '.deb package for amd64 and arm64. Install with sudo apt install ./file.deb.',
    windows: 'Windows',
    windowsD: '.zip with the .exe for x64 and arm64. Extract and run. The .exe is not signed: if SmartScreen warns, click More info → Run anyway.',
    source: 'Build from source',
    sourceD: 'Install Rust from rustup.rs. On Linux, install the windowing libraries first (libxkbcommon, wayland, gtk3).',
    args: 'To open straight into two folders:',
  },
  footer: { license: 'GPL-3.0 license, like the original project.', by: 'Independent project by', source: 'Source code' },
}

export default en
