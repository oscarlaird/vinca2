Is this usually temporary?
It seems suitable for long-text memorization,
but not for language or even for mathematics.

Rather, it could be used, as I use notes.
I write them, but never read them.

The importance of the srs application is not to serve
the cards, but to facilitate the formulation of knowledge itself.

Memorization is an important component of creativity.

The point isn't to have a faster lookup table.
A lookup table doesn't suffice when we need the 
whole structure available.

But usage, mere usage, provides that.

Good: (1) Connectivity & Hierarchy (2) Atomicity (3) Pruning

10c/d * 1000d = 10_000c
200B/c -> 2_000_000B (2MB)
It is very reasonable for the entire database to fit in 2MB.
So it can live in the browser. The problem is embeddings which could more than double this.
There has to be a significant model somewhere. This has to run somewhere.
We need a vector db as well as a db.
We need to embed at card creation time. (But may wish to defer.)
We are optimizing for the fewest codebase bytes, not fewest disk bytes.

We must have a backend to at a minimum provide the embeddings and the persistence.
I need an image renderer and a latex renderer.

Prioritized goals:
- addictive; habit-forming (meta: learntropy)
  - enjoyable statistics
  - enjoyable graphics
  - enforcement of the atomicity, card-deletion, orphan-prevention
  - desktop application
- discourage islands (1&2, 13, (3), (17) )
  - make cross-linking super fast and easy (easy search; suggested cross-links; date-based cross-links; derivative cross-links)
  - graph-connectivity requirements
  - audit links (?)
- enforce atomicity & short questions & short answers (4, 9&10, 12) (latex-friendly character limits)
  - prohibit multi-line questions or answers (100c/50c; no newline; prohibit the 1.2.3. pattern)
- discourage card creation & encourage card-deletion and pruning; perhaps of greater than 50%. (11)
  - clear estimated time-costs indicated
  - a pending/learning/staging zone where cards must abide for a week before being edited and confirmed.
  - aggressive card-deletion recommendation
  - easy topic-area suspension
- gracefully handle hiatuses
  - no "due dates"; merely an estimated inefficiency-cost of postponing reviews
- long-text memorization
- cloze and image support (5&6&8)
- teach the skill
  - undeletable srs philosophy cards
- enforce wozniak's rules

todo: study q->a giveaway and a->a giveaway

Low priority goals:
- cross-device sync
- public distribution
- extensibility

Anti-goals:
- deck sharing
- audio support
- language learning

Wozniak rules:
 1&2 learn before you memorize
 3 build on the basics
 4 minimum information principle
 5 cloze
 6 images
7 mnemonics (?!)
 8 graphic deletion
 9&10 avoid sets & enumerations
 11 combat interference -> eliminate
 12 fewer words
 13 refer to other memories
14 personalize
17 redundancy is good (does not contra atomicity)
18 sources
19 date stamping
20 prioritize

Nielson Patterns:
- atomic prompts
- active synthesis (write your own cards)
- desirable difficulty (aka learntropy)
- understanding not rote

Nielson Anti-patterns:
- orphan prompts
- passive consumption
- memorizing before understanding

My rules:
- maintain clustering / topic locality (?)