# Velx identity

**Velx** is the current working name for the desktop drawing overlay. Keep it in visible application surfaces while preserving existing crate names, settings keys, extension IDs, and D-Bus names until a deliberate migration is planned.

## Visual language

- Graphite surfaces keep the toolbar quiet against varied desktop content.
- A restrained teal accent marks active drawing state and selected controls. Annotation colors remain independent.
- Use Lucide line icons, soft rounded hit targets, subtle borders, and clear hover/focus states.
- Keep the live toolbar compact. Put infrequent actions and deeper preferences in attached panels.

## Product language

- **Pointer** is a tool alongside Pen, Highlighter, Shapes, and Eraser. Selecting Pointer passes clicks to the apps below; selecting an annotation tool enables drawing without a separate mode switch.
- Call annotations **marks**, screenshots **captures**, and timed removal **fade timing**.
- Prefer direct action names such as **Clear marks**, **Capture region**, and **Keep permanent marks after closing**.
- Keep shortcut hints and practical instructions next to the controls they explain. Avoid taglines and claims about implementation in user-facing copy.

## First-run guidance

“Select Pen, Highlighter, or a shape to mark up your screen. Select Pointer to interact with the apps underneath. Use Capture region to save a marked area.”

The README's **Getting started** section is the current onboarding surface. If an in-app welcome screen is added, keep this same three-step guidance and let users dismiss it without interrupting the overlay.
