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
  /** the dropzone: one button, three lines */
  zone: {
    title: "Drop your DJ logo here",
    or: "or choose a file",
    kinds: "PNG, JPG or WebP · optional",
  },
  usingOurs: "Using the TEKNAL STUDIO logo.",
  usingYours: "Using your logo.",
  /** only when a version was picked by hand */
  version: (tag: string) => `Version ${tag}`,
  useOurs: "Use the TEKNAL STUDIO logo",
  checking: "Checking your image…",
  button: "Install on my Y2",
  yourLogoAlt: "Your logo",
} as const;

/** Getting the Y2 ready to be written, a step at a time. */
export const prepare = {
  card: {
    title: "Remove the microSD card if one is inserted",
    button: "My device does not have an SD card in it",
  },
  power: {
    title: "Make sure the device is turned off",
    note: 'Hold the small bottom button on the right side until it says "Powering off".',
    button: "My device is powered off",
    /** what the Y2's own screen says as it turns off */
    onScreen: "Powering off",
  },
  cable: {
    title: "Connect the device with a USB-C cable",
    note: "Waiting for your Y2…",
    /** what the drawn Y2's screen says while it waits for the cable */
    onScreen: "PLUG ME IN, BABE",
  },
} as const;

export const installing = {
  lines: {
    firmware: "Getting the firmware",
    build: "Building your ROM",
    logo: "Adding your logo",
    flash: "Installing on your Y2",
  },
  /** in place of the build line when a ROM zip is flashed as it is */
  unpacking: "Unpacking your ROM",
  whileFlashing: "Leave the Y2 plugged in.",
  busy: (names: string[]) =>
    `These can stop your Mac from seeing the Y2: ${names.join(", ")}. Quit them?`,
  quitBusy: "Quit them and continue",
  retry: "Try again",
  /** after a failed test ROM or hand-picked version only */
  back: "Back",
  /** If the app itself, not the install, says no. */
  broken: {
    title: "The install stopped",
    body: "Nothing you did wrong. Try again; if it stops again, tell us this code: APP.",
    can_retry: true,
  },
} as const;

/** Not on any screen an ordinary user is shown: flash a ROM zip as it is. */
export const testRom = {
  stage: "Test ROM. Not the ordinary install.",
  zone: {
    title: "Drop a ROM .zip here",
    or: "or choose a file",
    kinds: "A rom_y2.zip: the scatter and its images",
  },
  none: "No ROM chosen.",
  note: "It will be written to the Y2 exactly as it is. Nothing is downloaded or checked, and no logo is added.",
  notZip: "That isn't a .zip file.",
  button: "Install this ROM",
  back: "Back",
} as const;

/** Not on any screen an ordinary user is shown: pick a version to install. */
export const versions = {
  stage: "Pick a version to install.",
  title: "Choose a version",
  loading: "Getting the list…",
  none: "No versions have been released yet.",
  latest: "Latest",
  prerelease: "Pre-release",
  retry: "Try again",
  back: "Back",
} as const;

export const quitGuard = {
  warning: "Your Y2 is being written. Quitting now can leave it unable to start.",
  windowsWarning: "Your Y2 is being written. If you quit, the app will finish writing in the background. Keep the Y2 plugged in and leave the PC on.",
  stay: "Keep going",
  leave: "Quit anyway",
} as const;

export const done = {
  title: "Installed",
  steps: [
    "Unplug the Y2, press the pinhole once with your paperclip, then turn it on. The first start takes a few minutes.",
    "Now put your card in.",
  ],
  howTo: "How to use your Y2",
  coffee: "Buy TEKNAL a coffee",
  again: "Flash another device",
} as const;

/** A short walkthrough of the Y2, a step at a time, from the done screen. */
export const howTo = {
  next: "Next",
  count: (n: number, of: number) => `${n} of ${of}`,
  steps: [
    {
      show: "logo",
      title: "Load your card",
      text: "Make sure your microSD card is fully rekordbox compatible. Export your library as if it were your USB stick to play a gig somewhere.",
    },
    {
      show: "wheel",
      title: "Scroll with the click wheel",
      text: "Clockwise motion on the click wheel to go down. Counter-clockwise to go up.",
    },
    {
      show: "hold",
      title: "Lock the buttons",
      text: "Hold the back/menu button for 3 seconds to turn on HOLD mode and stop any accidental button presses.",
    },
  ],
  /** under the last step: the way back out, and where to ask for help */
  unlock: "Turn off HOLD mode by holding back/menu another 3 seconds.",
  enjoy: "Enjoy your new device! Yell at me on Instagram for more help.",
  instagram: { label: "@DJ_TEKNAL", name: "DJ_TEKNAL on Instagram" },
  /** what the Y2 itself says while Back is held, and once it is locked */
  onScreen: { ring: "HOLD TO LOCK", on: "HOLD ON" },
  /** beside the menu button on the drawn Y2 while it is held */
  onButton: "HOLD",
} as const;
