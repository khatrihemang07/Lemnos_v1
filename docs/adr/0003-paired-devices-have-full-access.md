# Harnesses run with full access, also from paired devices

Every run has the harness's permission prompts off and can do whatever the user can do on the Mac, whichever device sent the message. Prompts would stall work started from a phone, and real work is the point of Lemnos.

## Consequences

- A lost paired device holds this power until it is removed on the Mac.
- Text a harness reads, such as a web page, could steer it into running commands.
- On a Mac, what an AI does counts as Lemnos. With Full Disk Access, Accessibility and Screen Recording switched on for Lemnos, as for a terminal, any run, also one started from a phone, can read Mail and Messages, control apps and see the screen. Lemnos cannot switch these on; only the person does, in System Settings.
- The app has the entitlements and usage texts a terminal has, so macOS can ask for the rest (Automation, camera, microphone, contacts and so on) rather than refuse. It is not in the App Sandbox.
