// Every word the user reads, in one place.

export const brand = "TEKNAL STUDIO";

export const checklist = {
  headline: "Your Crate In Your Pocket",
  intro: "You'll need these things to get started:",
  items: [
    { id: "y2", required: true, title: "An Innioasis Y2 player", notes: [] },
    {
      id: "card",
      required: true,
      title: "A microSD card",
      notes: [
        "This card will act as if it were your USB stick plugged into club standard DJ gear. Export your library onto this card.",
        "Format it as MS-DOS (FAT32) for maximum compatibility. Leave it out of the Y2 until the install is finished.",
      ],
    },
    {
      id: "pin",
      required: true,
      title: "A paperclip or SIM ejector tool",
      notes: ["Any small pin, to press the reset pinhole on the Y2."],
    },
    {
      id: "cable",
      required: true,
      title: "A USB-C cable",
      notes: ["The one that came with your Y2 works great!"],
    },
    {
      id: "logo",
      required: false,
      title: "Optional: your DJ logo",
      notes: ["To use as the boot logo. We'll animate it for you 😉"],
    },
  ],
  button: "I have everything",
  stage: "This is how your Y2 will start up.",
} as const;

export const logoStep = {
  dropBefore: "Drop your logo on the Y2, or",
  choose: "choose a file",
  title: "Boot logo",
  usingOurs: "Using the TEKNAL STUDIO logo. Drop your own on the Y2 to change it.",
  usingYours: "Using your logo.",
  useOurs: "Use the TEKNAL STUDIO logo",
  checking: "Checking your image…",
  warning: "Installing erases everything stored on the Y2 itself.",
  button: "Install on my Y2",
  yourLogoAlt: "Your logo",
} as const;
