# gig
Manage ```.gitignore``` files from templates. gig ships with GitHub's
[gitignore templates](https://github.com/github/gitignore) built in, and can use your own.

## Installation
Needs [Rust](https://rustup.rs). Run the install script as your own user, not with sudo:
```bash
./install
```
This builds gig with ```cargo install``` into ```~/.cargo/bin```.

## Usage
```bash
gig list [FILTER]           # list the available templates
gig show NAME               # print a template
gig init [-f] [NAME...]     # create a .gitignore from templates
gig add NAME...             # add templates to the .gitignore
gig remove NAME...          # remove templates from the .gitignore
gig update                  # update the templates in the .gitignore
gig add-untracked           # add the repository's untracked files
gig config                  # show the config and where templates come from
```
gig works on the ```.gitignore``` at the root of the current git repository, or in the current
directory outside a repository. Use ```--file PATH``` to work on a different file.

Templates can be named in full, e.g. ```Global/macOS```, or by the last part of their name,
e.g. ```macos```. Names are case-insensitive.

Each template is kept between marker lines, so it can be updated or removed later. Anything
outside the markers is left alone:
```
### gig: Python ###
__pycache__/
...
### end gig: Python ###
```

## Configuration
gig reads ```~/.config/gig/config.toml``` (or ```$XDG_CONFIG_HOME/gig/config.toml```, or the file
named by ```$GIG_CONFIG```). Every setting is optional:
```toml
# use the github/gitignore templates built into gig (default: true)
builtin = true

# directories of NAME.gitignore files, searched in order before the built-in
# templates. A template here replaces a built-in template with the same name.
# (default: the templates directory next to config.toml)
template_dirs = ["~/.config/gig/templates", "~/work/gitignores"]

# templates used by gig init when none are given (default: none)
default = ["Global/Linux", "Global/Vim"]
```
Templates in subdirectories are named with their path, e.g. ```work/Project.gitignore``` is
```work/Project```. Run ```gig config``` to see the settings in use.

## Shell completion
gig completes its commands, options and template names. Template names come from gig itself
each time you press Tab, so templates added to your template directories or config are offered
straight away. ```gig remove``` offers only the templates already in the ```.gitignore```.

Add one line to your shell's startup file:

| Shell | File | Line |
|---|---|---|
| bash | ```~/.bashrc``` | ```source <(COMPLETE=bash gig)``` |
| zsh | ```~/.zshrc``` | ```source <(COMPLETE=zsh gig)``` |
| fish | ```~/.config/fish/config.fish``` | ```COMPLETE=fish gig \| source``` |

In zsh the line must come after ```compinit```. If a plugin manager such as antigen runs
```compinit``` later, put this in a file named ```_gig``` in a directory on your ```fpath```
instead:
```zsh
#compdef gig
source <(COMPLETE=zsh gig)
_clap_dynamic_completer_gig "$@"
```

## Updating the built-in templates
The built-in templates come from the ```templates/github``` submodule and are compiled into gig.
To update them:
```bash
git submodule update --remote templates/github
./install
```

## License
[MIT](LICENSE)
