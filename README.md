# Forge

An interactive terminal UI for browsing and executing common shell commands.

![Forge Screenshot](image/screen.png)

## What is Forge?

Forge is a command-line tool that helps you find and execute terminal commands quickly. Browse through categorized commands, fill in parameters, and execute them instantly.

## Features

- **Interactive TUI**: Navigate with keyboard between categories and commands
- **330+ Commands**: Pre-configured common commands across 19 categories
- **Parameter Input**: Automatic prompts for command parameters
- **Instant Execution**: Commands run immediately in your terminal
- **Customizable**: Easy YAML configuration for adding your own commands

## Installation

```bash
# Build the project
cargo build --release

# Install
mkdir -p ~/.local/bin ~/.config/forge
cp target/release/forge ~/.local/bin/
cp commands.yaml ~/.config/forge/

# Add to PATH (if not already)
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
source ~/.zshrc
```

## Usage

Simply run:
```bash
forge
```

**Controls:**
- `↑`/`↓` - Navigate
- `Tab` / `←`/`→` - Switch between categories and commands
- `Enter` - Execute command
- `q` / `Esc` - Quit

## Example

1. Launch forge
2. Navigate to "Git - Basic"
3. Select "Commit"
4. Enter commit message when prompted
5. Command executes: `git commit -m "your message"`

## Categories

**19 categories with 330+ commands:**

- Git (Basic, Branches, History, Advanced)
- File System
- Network
- Docker
- Kubernetes
- Rust/Cargo
- Node.js/npm
- Python/pip
- Process Management
- Text Processing
- Shell & History
- Grep Advanced
- SCP Advanced
- Pipes & Filters
- System Info
- Archives
- Tmux

## Configuration

Edit `~/.config/forge/commands.yaml` to add your own commands:

```yaml
categories:
  - name: "My Commands"
    description: "Custom commands"
    commands:
      - name: "Deploy"
        description: "Deploy to production"
        command: "./deploy.sh {environment}"
        params: ["environment"]
```

Commands are searched in:
1. `~/.config/forge/commands.yaml` (installed location)
2. `./commands.yaml` (current directory)

## Requirements

- Rust 1.70+
- Unix-like system (macOS, Linux)

## License

MIT
