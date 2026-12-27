# The Microsoft Store

A program from the Store starts without the warning of Windows, because Microsoft signs it. For that it has to be a package (MSIX). It holds the same `nomangle.exe` as the release, and one more file.

| File | What it is |
|---|---|
| `AppxManifest.xml` | what Windows has to know: name, pictures, the word `nomangle` for a terminal, the entry in the right-click menu |
| `../../crates/menu` | the library behind that entry. A package cannot write its entry into the registry, so Windows asks this library, in a small program of its own |
| `make_package.py` | packs everything. Needs Windows with its SDK |
| `identity.test.json` | names for tests. The Store does not take a package with them |
| `identity.json` | the names that the Store has given to us. They stand in Partner Center under "Product identity" and are no secret. The file is not there yet: it has the same three lines as the one for tests |
| `Assets`, `Strings` | the sign in all sizes, and one sentence in both languages |
| `listing.md`, `screenshots` | what stands in the Store. `check_listing.py` looks whether the texts keep the limits |

What is different in the package, and why:

- **The entry in the right-click menu** is there from the start, on Windows 11 in the first menu. The tick in the first window still takes it away. NoMangle does not stand under "Open with", because then Windows would ask at the next double click on a CSV which program shall open it.
- **Nothing of ours stays in the registry.** What the program writes there is seen only by the package, and goes together with it.
- **A CSV below `AppData` is not replaced.** Windows shows a [new file there](https://learn.microsoft.com/windows/msix/desktop/flexible-virtualization) only to the package that made it, and takes it away with the package. So NoMangle asks Windows where the new file really lies, before it takes the place of the old one, and says so. A second file goes into its own folder.
- **An update waits for the person.** On Windows 11 from version 24H2 on, Windows does not close the program for a new version while it is running (`UpdateWhileInUse`). An older Windows can close it. The program asks to be started again then, with the CSV that was open, but Windows Server 2022 did not do that in our test. Nothing is lost: what was saved in Excel stands in the list as soon as the CSV is opened with NoMangle again. The `.exe` asks for the same, for the night in which Windows starts anew.
- **It sees the entry of the `.exe` and cannot take it away.** Whoever has both reads that in the first window, with the way to go.
- **Windows installs and uninstalls it.** The folder `NoMangle` with the earlier versions of the CSV files stays after that. "Remove NoMangle" in the program deletes it before.

The library is for x64, and so is the program. On a PC with an ARM processor both need Windows 11: Windows 10 runs no x64 programs there.

`tests/windows/store.py` installs the package on one of GitHub's machines, uses it, uninstalls it and looks for what is left.

## A new version

1. `python packaging/store/make_package.py target/release target/store/NoMangle.msix --identity packaging/store/identity.json`, or let GitHub do it: as soon as `identity.json` is there, every run of the tests that makes the package keeps this one too, as `package-for-the-store`.
2. Upload it in Partner Center. It needs no signature.
3. Write into "What's new" what stands in `CHANGELOG.md`.
