# AUR — PDF Reader CP

Pacchetto sorgente `pdf-reader-cp` 3.18.5 in `pdf-reader-cp/`
(`PKGBUILD`, `.SRCINFO`, `LICENSE` 0BSD per i file di packaging;
il programma resta MIT).

Niente pacchetto `-bin`: il sorgente è disponibile e si compila con Cargo,
quindi un solo pacchetto evita duplicati in AUR.

## Invio in AUR (serve account AUR di Jos + chiave SSH)

1. Crea account su https://aur.archlinux.org/ (se non ce l'hai).
2. Genera chiave dedicata: `ssh-keygen -f ~/.ssh/aur`
3. Incolla la chiave pubblica (`~/.ssh/aur.pub`) nel profilo AUR, *My Account*.
4. In `~/.ssh/config`:

   ```
   Host aur.archlinux.org
     IdentityFile ~/.ssh/aur
     User aur
   ```

5. Pubblica (branch `master`):

   ```bash
   git -c init.defaultBranch=master clone ssh://aur@aur.archlinux.org/pdf-reader-cp.git
   cp packaging/aur/pdf-reader-cp/PKGBUILD packaging/aur/pdf-reader-cp/.SRCINFO packaging/aur/pdf-reader-cp/LICENSE pdf-reader-cp/
   cd pdf-reader-cp
   makepkg --printsrcinfo > .SRCINFO
   git add PKGBUILD .SRCINFO LICENSE
   git commit -m "pdf-reader-cp 3.18.5-1"
   git push origin master
   ```

Prima dell'invio deve esistere il tag GitHub `v3.18.5` in questo repository
(il PKGBUILD scarica quel tag). A ogni nuova versione: aggiorna `pkgver`,
rigenera `.SRCINFO` con `makepkg --printsrcinfo > .SRCINFO` e ripeti commit/push.
