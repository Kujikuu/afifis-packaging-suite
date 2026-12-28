# Help with Afifi's Packaging Suite

Thank you for helping. You can write in English or Arabic.

## Report a problem

Open an issue and say:

- what you did, what you expected, and what happened
- what Help > About > Copy details gives you: the version and your system
- the file, if one doesn't open or comes out wrong. Issues are public, so don't attach a client's work.

## Send a change

1. For anything bigger than a small fix, open an issue first, so nobody works for nothing.
2. Fork the repository and make a branch.
3. Make the change, with a test when it changes what the program does.
4. Run the checks below.
5. Open a pull request. Say what someone using the program will notice, and add a picture if a screen changes.

One change for each pull request is easiest to look at.

## Checks

    cargo fmt --all
    cargo test -p tayya-geom        # the crate you changed
    cargo test --workspace          # everything, this takes several minutes

The build should give no warnings.

## How the code is written

- Short and plain names, and comments that say why. Someone new to Rust should be able to follow it.
- No code for what might be needed one day.
- The README has a map of the crates. A project changes only through `Doc::change`, which also takes care of undo.
- The program is for people who design boxes, not for programmers. A new tool belongs in "All tools" unless
  everybody needs it, so that the five steps stay easy.

## Texts and Arabic

Every text on the screen is written in English in the code. Its Arabic is in `crates/tayya-app/assets/arabic.txt`,
or `arabic_library.txt` for the names of designs: the English line, and the Arabic one below it. A test tells you
when one is missing. The Arabic is simple standard Arabic (فصحى). Terms of the trade keep the word that people in
a print shop say, in Arabic letters: بليد, داي كت, فلوت. Digits are 1, 2, 3.
If you don't write Arabic, say so in the pull request and someone will help.

## New box designs

Designs are in `crates/tayya-library/src/designs`, and the parts they are made of are plain text files in
`crates/tayya-library/components`. A design has to fold without parts going through each other, at small and large
sizes, and be different from those that are there. The tests check that, and this shows it:

    cargo run --release -p tayya-fold --example boxes -- out.png "^A20.20.03.03"

Draw designs yourself or from an open standard such as ECMA or FEFCO. Don't copy them from the library or the files
of another program.

## Licence of your work

By sending a pull request you agree that your work is published under the
[GNU General Public License, version 3](LICENSE), like the rest, and that the official installers may include it
together with the Somar Sans font, which isn't free software. You keep the copyright on what you wrote. Only send
what is yours, or what its licence lets you send, and say where it came from.
