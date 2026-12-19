# Domain docs

How engineering skills should consume this repo's domain documentation when exploring the codebase.

## Before exploring, read these

- `GLOSSARY.md` at the repo root.
- ADRs under `docs/adr/` that touch the area being changed.

If these files don't exist, proceed without calling out their absence. The domain-modeling skill creates them when the project resolves terminology or records a decision.

## Layout

This repo uses a single-context layout:

```
/
├── GLOSSARY.md
├── docs/
│   └── adr/
└── crates/
```

## Use the glossary's vocabulary

When output names a domain concept in an issue title, proposal, hypothesis, or test name, use the term defined in `GLOSSARY.md`. Don't replace defined terms with synonyms.

If the needed concept isn't in the glossary, reconsider whether the project uses that language. If the gap is real, record it for domain modeling.

## Flag ADR conflicts

If proposed work contradicts an existing ADR, state the conflict rather than silently overriding it:

> Contradicts ADR-0007, but may be worth reopening because...
