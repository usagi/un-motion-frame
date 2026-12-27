# Windows / WSL2 interoperability

This test binds one temporary UDP port on the private address of the WSL2 guest.
It uses a disposable pairing code supplied over stdin, does not announce a service
and does not start an application, camera, or game. Run only on an isolated host.

Build this workspace with `cargo build --locked` on both platforms. From Windows run
`python wsl.py /absolute/linux/path/to/unmf-interop C:/absolute/windows/path/to/unmf-interop.exe`.
Use the default WSL2 distribution with Python 3 and a private guest IPv4 address.

The Linux publisher emits a head rotation, release of Body and a new observation
with increasing sequence numbers. The subscriber validates three consecutive
decoded live frames, stays open across publisher exit and checks another three
from a new sender instance with a fresh counter. This verifies transport and
decoding in that direction. Product-side selection and stale input rejection
are separate tests. This test does not imply connectivity on a physical LAN.
