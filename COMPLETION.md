# LPM Bash Completion

To enable bash completion for lpm, run:

```bash
# Generate and save completion script
lpm completion --shell bash > ~/.local/share/bash-completion/completions/lpm

# Or for system-wide installation (requires root)
sudo lpm completion --shell bash > /usr/share/bash-completion/completions/lpm
```

Then reload your shell or run:
```bash
source ~/.bashrc
```

## Other Shells

LPM supports completion for multiple shells:

### Zsh
```bash
lpm completion --shell zsh > ~/.zsh/completion/_lpm
```

### Fish
```bash
lpm completion --shell fish > ~/.config/fish/completions/lpm.fish
```

### PowerShell
```powershell
lpm completion --shell powershell > lpm.ps1
```

After generating, you'll have full tab completion for all lpm commands and options!
