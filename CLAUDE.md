# Melue

A music player (Tauri v2: Vue 3 + TypeScript, Rust), the first of the KAEL home apps. Status, decisions and roadmap:
the playbook's `projects/melue.md`.

**The kit first:** the suite's look, components and shared Rust parts are in **kael-kit** (`@kael/kit`, crate
`kael-kit`; catalog: `node_modules/@kael/kit/README.md`, repo `C:\MineTing\Coding\kael-kit`). Read the catalog before
writing UI or a backend part, and use the kit's. Something another app needs too goes into the kit (made general), not
copied here; a fix to a kit part is made in the kit (a kit commit and tag, then `npm update @kael/kit` /
`cargo update -p kael-kit`). New shadcn components go into the kit, in Melue's style.

Checks: `npm run check` (type check and the kit's colour check), `npm run build`, `cargo test` in `src-tauri`. Dev app:
`npm run tauri dev` (Melue Dev, its own data); phone: `npm run android:install`. No official build unless Simon asks.
