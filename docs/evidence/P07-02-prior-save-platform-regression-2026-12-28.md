# P07-02: prior-save compatibility across checkout platforms

Exact hosted CI 52196222418 passed the compiled runtime suite on Windows
and Ubuntu, but the Windows Python setup test rejected a hardcoded Linux
contract digest. No gameplay regression was found.

The producer binds the byte-exact Product Scope Matrix as mode authority.
In a controlled local reproduction, changing only that matrix from LF to
CRLF changed the reconstructed prior contract digest from
`a3a76d663b1d08e94f636c475851800dd35c633b5b6d2a335865c66d45236b53`
to the exact Windows CI digest
`eb48741907b130c3f5a07c8aae5be7c6c6178fb17d7605ba18e0914dd05bd392`.
Only mode authority and the overall digest differed. Git archive honors
checkout newline configuration; the existing historical archive path has
already passed both platforms.

Instead of allowing either digest, the test fetches and executes the
exact prior producer at `44eea92d1530a65008b5245bc04434acc8f7b4ea`
in an isolated archive on the test platform. It requires complete field
equality and the current authoritative map-resolving verifier's exact
contract result. No production identity or provenance was modified.
The existing exact 6ec producer regression remains mandatory.
