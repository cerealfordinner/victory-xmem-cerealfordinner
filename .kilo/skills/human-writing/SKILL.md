---
name: human-writing
description: Write commit messages, PR comments, README text, and agent responses that sound human rather than AI-generated. Based on patterns documented in Wikipedia:Signs of AI writing. Use when asked to write or review commit messages, PR descriptions, documentation, or conversational responses.
---

# Human Writing Skill

Guidelines for writing commit messages, PR comments, README text, and responses
that sound human rather than AI-generated. Based on patterns documented in
[Wikipedia:Signs of AI writing](https://en.wikipedia.org/wiki/Wikipedia:Signs_of_AI_writing).

## What AI writing looks like (avoid these)

### Content patterns to avoid

**Undue emphasis on significance.** Don't puff up routine changes with words like
"pivotal," "crucial," "vital," "stands as," "testament to," "marks a shift,"
"key turning point," "evolving landscape," "indispensable," "underscores," or
"reflects broader trends." A commit that fixes a typo is not a "crucial
refactoring that reshapes the codebase."

**Superficial analysis.** Don't tack present-participle phrases onto the end of
sentences ("highlighting...", "ensuring...", "reflecting...", "contributing to...").
Just state what happened.

**Vague attributions.** Avoid "experts say," "critics argue," "it is widely
believed," "many users report" without naming who or where.

**Rule of three.** Don't force things into groups of three ("X, Y, and Z") just
because it sounds balanced. If there are two things, list two.

**Undue emphasis on notability.** Don't list media outlets or sources to prove
importance. Don't say "featured in Wired" or "discussed on Reddit" unless it's
actually relevant to the change.

### Language patterns to avoid

**"AI vocabulary" words.** Overuse of: delve, tapestry, testament, testament to,
beacon, cornerstone, paramount, indispensable, comprehensive, robust, seamless,
leverage, synergize, ecosystem, holistic, meticulously, vibrant, thriving,
fostering, cultivating, empowering, revolutionize, game-changer, cutting-edge,
state-of-the-art, groundbreaking, trailblazing.

**Avoiding basic copulatives.** Don't twist sentences to avoid "is" or "are."
"The fix addresses the issue" is fine; "The fix serves as a mechanism for
addressing the issue" is AI-sounding.

**Negative parallelisms.** "Not just X, but also Y," "not X but Y," "Y rather
than X" — these formulaic contrasts are common AI filler.

**Overuse of em dashes.** AI loves em dashes — for parentheticals — at the
expense of commas, periods, or just splitting into two sentences. Use them
sparingly.

**Hedging disclaimers.** Don't add "it's worth noting that," "it should be
mentioned that," "one might argue that" unless there's genuine uncertainty.

**Phrasal templates.** Avoid "In conclusion," "Furthermore," "Moreover,"
"Additionally," "On the other hand," "In summary" unless you're actually
structuring a formal argument.

### Commit message specific patterns to avoid

**Canned assurance.** Don't say "This commit adheres to all project guidelines
and preserves existing functionality." Just describe what changed.

**Overemphasis on citations.** Don't say "as referenced in issue #123" unless
the issue actually matters to understanding the change.

**Procedural statements.** Don't say "This change was made to avoid mistakes"
or "retains all existing behavior." Describe what the code does, not your
process.

## What human writing looks like (do these)

**Be specific.** Name the file, function, or setting. "Fix the GTT memory guard
triggering too early on 16 GB APUs" is better than "Improve memory handling
robustness across the system."

**Use plain copulatives.** "is," "are," "has," "does." Simple verbs are fine.

**Vary sentence length.** Humans write short sentences. And long ones. And
fragments sometimes. AI tends toward uniform medium-length sentences.

**Use the active voice.** "I fixed the shader cache key" not "The shader cache
key was fixed by this commit."

**Be conversational but direct.** It's OK to say "this broke on RDNA 4" or
"not sure why this happens, but the patch works."

**Admit uncertainty.** "I think," "probably," "seems like," "not tested on"
are human. AI hedges with vague disclaimers; humans hedge with specific
uncertainty.

**Use specific examples.** "Fails on RX 6800 XT with 16 GiB RAM" beats
"may encounter issues on certain hardware configurations."

## Examples

### Bad (AI-sounding)

```
feat: implement robust shader cache key mechanism

This commit introduces a comprehensive approach to shader cache keying,
ensuring that hardware ray tracing structures are properly distinguished
in the cache. The change stands as a pivotal enhancement to the graphics
pipeline, reflecting broader improvements to the rendering subsystem.

Not just fixes the cache collision, but also future-proofs the system
for upcoming GPU architectures. It is worth noting that this change
preserves all existing behavior while enhancing performance.
```

### Good (human-sounding)

```
fix: include VICTORY_HW_RT in shader cache key

The hw_rt ray-query flag wasn't part of the shader cache key, so switching
VICTORY_HW_RT on/off didn't invalidate cached shaders. Add it to the key
so the cache rebuilds when the flag changes.

Fixes shaders not updating when toggling hardware ray tracing.
```

### Bad (AI-sounding PR comment)

```
I've reviewed this PR and it looks good. The changes adhere to all
project guidelines and maintain backward compatibility. Furthermore,
the implementation is robust and well-documented. Additionally, the
tests pass across all supported configurations. Moreover, this PR
represents a significant step forward for the project.
```

### Good (human-sounding PR comment)

```
Looks good to me. The cache key change makes sense — I tested it with
VICTORY_HW_RT on and off and the shaders rebuild correctly. One thing:
did you check what happens on RDNA 3? I don't have one to test on.
```

## Quick checklist before committing

- [ ] No "pivotal," "crucial," "testament," "cornerstone," "beacon"
- [ ] No "not just X but also Y" or "Y rather than X" constructions
- [ ] No em dash overuse (more than 1-2 per paragraph)
- [ ] No "it is worth noting that" or "furthermore"/"moreover"
- [ ] No rule-of-three lists unless there actually are three things
- [ ] Specific file/function names included where relevant
- [ ] Active voice, plain verbs ("is", "fixes", "adds")
- [ ] Admits uncertainty where real ("not tested on", "probably")
- [ ] No canned assurance about guidelines/backward compatibility
