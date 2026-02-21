# LucyOS Bash Completion

To enable bash completion for lucyos, run:

```bash
# Generate and save completion script
lucyos completion --shell bash > ~/.local/share/bash-completion/completions/lucyos

# Or for system-wide installation (requires root)
sudo lucyos completion --shell bash > /usr/share/bash-completion/completions/lucyos
```

Then reload your shell or run:
```bash
source ~/.bashrc
```

## Other Shells

LucyOS supports completion for multiple shells:

### Zsh
```bash
lucyos completion --shell zsh > ~/.zsh/completion/_lucyos
```

### Fish
```bash
lucyos completion --shell fish > ~/.config/fish/completions/lucyos.fish
```

### PowerShell
```powershell
lucyos completion --shell powershell > lucyos.ps1
```

After generating, you'll have full tab completion for all lucyos commands and options!
