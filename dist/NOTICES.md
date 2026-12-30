# Zenith distribution notes

Zenith uses the GNU General Public License, version 3 or later. See LICENSE.
The installed notices directory lists the Rust dependency licenses and the
files in the platform runtime. Anton, IBM Plex Mono, Inter, Outfit, Moonrise Display and Space Grotesk each have a
separate SIL Open Font License file in this directory.

The Zenith-specific integration code is part of Zenith under the GNU
General Public License, version 3 or later. The embedded Forma engine
and its icons retain their MIT license. See Forma-MIT.txt and
Forma-third-party.txt for the copyright and dependency notices.

This software is based in part on the work of the Independent JPEG Group.

Linux packages include a version-specific Qt runtime and use the system
libmpv, FFmpeg and SQLite packages. Install the system recorder separately.
Windows packages include Qt, libmpv, FFmpeg with its shared codec libraries
and SQLite. The Windows build workflow records the exact runtime archives and
checksums. Components retain their respective licenses.

Find the matching source archive beside your installer at
https://github.com/Draysh/zenith-releases/releases. It contains Zenith,
the Rust dependencies, build scripts and linux-runtime-sources.tar.gz.
For the Windows media libraries and Qt see docs/windows-runtime.md
in the source archive or windows-runtime.md in the Windows notices.
See rust-notices.txt for the Rust dependency notices.
Linux installs these files in ~/.local/lib/zenith/<version>/notices.
Windows installs them in the notices folder next to zenith-clips.exe.
