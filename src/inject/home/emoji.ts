// Small emoji chooser, shared by the in-page edit mode and the settings window.

const CHOICES = [..."🎵🎶🎧🎤🎸🎹🥁🎷🔥⭐💜💙💚🧡🖤🤍✨🌙☀️🌈❄️🌊🌴🍂🎉🕺💃🚗🏋️😴📚🎮"].reduce<string[]>(
  // Keeps the variation selector with its symbol.
  (all, c) => (c === "\uFE0F" ? [...all.slice(0, -1), all.at(-1) + c] : [...all, c]),
  [],
);

/** `choose("")` removes the emoji; `cancel` closes without a change. */
export function emojiPicker(current: string, choose: (emoji: string) => void, cancel: () => void): HTMLDivElement {
  const box = document.createElement("div");
  box.className = "emojis";
  const add = (text: string, label: string, onClick: () => void, cls = "emoji") => {
    const b = document.createElement("button");
    b.type = "button";
    b.className = cls;
    b.textContent = text;
    b.setAttribute("aria-label", label);
    b.onclick = (e) => {
      e.preventDefault();
      e.stopPropagation();
      onClick();
    };
    box.append(b);
  };
  for (const emoji of CHOICES) add(emoji, `Choisir ${emoji}`, () => choose(emoji));
  const input = document.createElement("input");
  input.type = "text";
  input.defaultValue = current;
  input.maxLength = 16;
  input.placeholder = "Autre (Windows + ;)";
  input.setAttribute("aria-label", "Autre emoji");
  input.onkeydown = (e) => {
    e.stopPropagation();
    if (e.key === "Enter") choose(input.value.trim());
    if (e.key === "Escape") cancel();
  };
  box.append(input);
  add("Aucun", "Retirer l'emoji", () => choose(""), "text");
  add("Fermer", "Fermer sans changer", cancel, "text");
  return box;
}
