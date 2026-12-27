# The Microsoft Store

A program from the Store starts without the warning of Windows, because Microsoft signs it. For that it has to be a package (MSIX). It holds the same `nomangle.exe` as the release, and one more file.

| File | What it is |
|---|---|
| `AppxManifest.xml` | what Windows has to know: name, pictures, the word `nomangle` for a terminal, the entry in the right-click menu |
| `../../crates/menu` | the library behind that entry. A package cannot write its entry into the registry, so Windows asks this library, in a small program of its own |
| `make_package.py` | packs everything. Needs Windows with its SDK |
| `identity.test.json` | names for tests. The names for the Store stand in Partner Center under "Product identity", and then in `identity.json` |
| `Assets`, `Strings` | the sign in all sizes, and one sentence in both languages |
| `listing.md`, `screenshots` | what stands in the Store. `check_listing.py` looks whether the texts keep the limits |

What is different in the package, and why:

- **The entry in the right-click menu** is there from the start, on Windows 11 in the first menu. The tick in the first window still takes it away. NoMangle does not stand under "Open with", because then Windows would ask at the next double click on a CSV which program shall open it.
- **Nothing of ours stays in the registry.** What the program writes there is seen only by the package, and goes together with it.
- **Windows installs and uninstalls it.** The folder `NoMangle` with the earlier versions of the CSV files stays after that. "Remove NoMangle" in the program deletes it before.

`tests/windows/store.py` installs the package on one of GitHub's machines, uses it, uninstalls it and looks for what is left.

## A new version

1. `python packaging/store/make_package.py target/release target/store/NoMangle.msix --identity packaging/store/identity.json`, or take the package from the last run of the tests for this version.
2. Upload it in Partner Center. It needs no signature.
3. Write into "What's new" what stands in `CHANGELOG.md`.
