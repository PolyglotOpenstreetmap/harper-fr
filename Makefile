# SPDX-License-Identifier: Apache-2.0
# After the Makefile of sk-spell/harper-sk, copyright 2026 Branislav Klocok.
#
# Rebuild the French data for Harper from the dictionary Firefox has, in mozilla-l10n/firefox-l10n.
#
#   make               fetch + build
#   make fetch         clone or update the source (only the French folder)
#   make build         regenerate the data
#   make freq-classes  regenerate data/frequency/classes.tsv (after a build)
#   make check         unit tests, then hold data and plugin against hunspell
#
# To build against an existing checkout instead of cloning:
#   make build UPSTREAM=../firefox-l10n

SOURCE_URL ?= https://github.com/mozilla-l10n/firefox-l10n.git
FREQ_URL   ?= https://raw.githubusercontent.com/hermitdave/FrequencyWords/master/content/2018/fr/fr_full.txt
UPSTREAM   ?= upstream/firefox-l10n
FOLDER      = fr/extensions/spellcheck/hunspell
DATA       ?= data
PYTHON     ?= python3
# The OpenSubtitles frequency list (content CC BY-SA 4.0). Not committed.
FREQ_LIST  ?= fr_full.txt
ACCEPTS    ?= plugin/target/release/examples/accepts

# The last change of the French files, not of the repository, which holds many languages.
# Lazy, so that it asks the checkout `make fetch` has just made.
REV = $(shell git -C $(UPSTREAM) log -1 --abbrev=12 --format='%h (%ad)' --date=short -- $(FOLDER)/fr.dic $(FOLDER)/fr.aff 2>/dev/null || echo unknown)

.PHONY: all fetch build freq-classes test precision coverage check

all:
	$(MAKE) fetch
	$(MAKE) build

fetch:
	@if [ -d "$(UPSTREAM)/.git" ]; then \
	  echo "updating $(UPSTREAM)"; git -C "$(UPSTREAM)" pull --ff-only; \
	else \
	  echo "cloning into $(UPSTREAM)"; \
	  git clone --filter=blob:none --sparse "$(SOURCE_URL)" "$(UPSTREAM)" && \
	  git -C "$(UPSTREAM)" sparse-checkout set $(FOLDER); \
	fi

build:
	$(PYTHON) scripts/build_data.py $(UPSTREAM)/$(FOLDER)/fr -o $(DATA) --source-rev "$(REV)"
	@echo "built from mozilla-l10n/firefox-l10n $(REV)"

$(FREQ_LIST):
	curl -sSfL -o $@ "$(FREQ_URL)"

freq-classes: $(FREQ_LIST)
	$(PYTHON) scripts/freq_classes.py --dict $(DATA)/dictionary.dict \
	  --annotations $(DATA)/annotations.json --list $(FREQ_LIST) -o $(DATA)/frequency/classes.tsv

test:
	$(PYTHON) -m unittest discover -s scripts -p 'test_*.py'

precision:
	$(PYTHON) scripts/check_data.py precision --hunspell $(UPSTREAM)/$(FOLDER)/fr

coverage: $(FREQ_LIST)
	cd plugin && cargo build --release --example accepts
	$(PYTHON) scripts/check_data.py coverage --hunspell $(UPSTREAM)/$(FOLDER)/fr \
	  --words $(FREQ_LIST) --accepts $(ACCEPTS)

check: test precision coverage
