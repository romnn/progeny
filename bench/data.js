window.BENCHMARK_DATA = {
  "lastUpdate": 1796222747078,
  "repoUrl": "https://github.com/romnn/progeny",
  "entries": {
    "Generated-crate compile cost": [
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "666adf55dccac482f8d861c7d6e9eedcde13d2a7",
          "message": "fix(ci): rank bundle in the layer table, and keep a strict client free of lenient-only code (#57)\n\n* refactor(doc): own a bundle's root types, and rank bundle in the layer table\n\n`bundle` and `doc` imported each other, so `bundle` could not be ranked and `xtask lint-layers`\nfailed on every push since bundles landed. `Direction` and `Selected` are part of the parsed\ndocument, so they live in `doc` now; `bundle` builds them and sits between `doc` and `resolve`.\n`progeny::Direction` is unchanged.\n\n* fix(support): leave the lenient-only report method out of a strict client\n\n* chore(fmt): format the workspace with rustfmt",
          "timestamp": "2026-10-18T22:12:12+02:00",
          "tree_id": "3ccb4e6dc075177589e747849ac4e2838c7f8048",
          "url": "https://github.com/romnn/progeny/commit/666adf55dccac482f8d861c7d6e9eedcde13d2a7"
        },
        "date": 1792354635507,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3011.97265625,
            "range": "± 2.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1251.4296875,
            "range": "± 2.0",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 334.1184892654419,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "e8a101647e17428289900a7e18f3bfc8514f4ea8",
          "message": "feat(xtask): check corpus documents in parallel with --jobs (#58)\n\n`corpus`, `regen-snapshots` and `payloads` take `--jobs N`, defaulting to the smallest of four,\nthe cores, and what the free memory covers at about 4 GiB per document generated, 10 GiB per\ncrate compiled and 15 GiB per crate compiled through the derive. Documents run on a rayon pool\nand report in manifest order, so output and snapshots are the same whatever N is. Each worker\ncompiles in a cargo target directory of its own, because cargo locks one for a whole build, and\na document selected twice is checked once. CI keeps its compile and payload steps at `--jobs 1`.",
          "timestamp": "2026-10-18T23:14:51+02:00",
          "tree_id": "92a32e579f211f4404b123a4449e65ade6bce123",
          "url": "https://github.com/romnn/progeny/commit/e8a101647e17428289900a7e18f3bfc8514f4ea8"
        },
        "date": 1792358318189,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3010.485676765442,
            "range": "± 1.7",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1256.778645515442,
            "range": "± 0.9",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 332.8776035308838,
            "range": "± 1.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "afed8d215e7327b9f78c622f0d0f663ab62b40bf",
          "message": "feat(shape): read string enums in a union that lists null as one optional enum (#59)\n\n* feat(xtask): check corpus documents in parallel with --jobs\n\n`corpus`, `regen-snapshots` and `payloads` take `--jobs N`, defaulting to the smallest of four,\nthe cores, and what the free memory covers at about 4 GiB per document generated, 10 GiB per\ncrate compiled and 15 GiB per crate compiled through the derive. Documents run on a rayon pool\nand report in manifest order, so output and snapshots are the same whatever N is. Each worker\ncompiles in a cargo target directory of its own, because cargo locks one for a whole build, and\na document selected twice is checked once. CI keeps its compile and payload steps at `--jobs 1`.\n\n* feat(shape): read string enums in a union that lists null as one optional enum\n\n`oneOf: [{enum: [\"a\", null]}, {enum: [\"b\"]}]`, the 3.0 `nullable` spelling of each branch, is\n`Option` of one enum of every listed string, where it used to degrade to arbitrary JSON. A\nlisted `null` counts only where the branch's own `type` admits it.",
          "timestamp": "2026-10-18T23:15:38+02:00",
          "tree_id": "4eda0ceb77473c1be5295d714fbc59e9709d0169",
          "url": "https://github.com/romnn/progeny/commit/afed8d215e7327b9f78c622f0d0f663ab62b40bf"
        },
        "date": 1792358676033,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3011.171875,
            "range": "± 4.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1250.6119785308838,
            "range": "± 1.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 332.78125,
            "range": "± 1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "446662525ad7ccf2461444247df783ec2295bde4",
          "message": "fix(shape): reach a union's catch-all past branches that read values their schema refuses (#62)\n\nA last branch that admits every value of its kind, `{}`, `{type: object}` or\n`{type: array}`, is reached only by what the branches before it refuse. An\nearlier branch whose type accepts what its own schema refuses, such as an\nunlisted enum value or a member union's fallback, took the catch-all's\npayloads, so the union now degrades there instead. An open earlier struct of\nplain members still stays typed, as does an unconstrained object or list\ncatch-all, which degraded before.\n\nA later branch is taken to carry only the members it declares, now written\ndown on `rejects`. Judging an open later branch by every payload it validates\ninstead degrades about 200 more unions across the corpus.\n\nPart of #22.",
          "timestamp": "2026-10-19T00:59:06+02:00",
          "tree_id": "cd1e5c6d135234a4cd85c8f0ac0dff412b28a320",
          "url": "https://github.com/romnn/progeny/commit/446662525ad7ccf2461444247df783ec2295bde4"
        },
        "date": 1792364690775,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3010.950520515442,
            "range": "± 3.9",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1251.727864265442,
            "range": "± 2.7",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 332.65625,
            "range": "± 1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "11cc5f648955a2a20a51ca7b125a0a0e29583b39",
          "message": "fix(shape): let a later number branch keep the fractions an earlier integer cannot hold (#63)\n\n`oneOf: [{type: integer, enum: [1]}, {type: number, enum: [2.5]}]` degraded,\nbecause the integer lists its values and the number branch lists one it does\nnot. The generated `i64` refuses `2.5`, so the later branch is reached, and\nthe union stays typed. A value counts as refused only by what it is: a\nfractional number against an integer, or a negative one against an unsigned\ninteger. `2.0` equals `2`, which the integer reads, so it still degrades.\n\nCompletes #22.",
          "timestamp": "2026-10-19T01:31:19+02:00",
          "tree_id": "5c3e804d33fdc64b838a1f10a370136abb39aada",
          "url": "https://github.com/romnn/progeny/commit/11cc5f648955a2a20a51ca7b125a0a0e29583b39"
        },
        "date": 1792366594875,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3011.591145515442,
            "range": "± 1.9",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1252.2877597808838,
            "range": "± 1.7",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 333.5377597808838,
            "range": "± 1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "cf06eccb8511e5e7af418dcf7cb0ce3ba6bcd102",
          "message": "fix(render): read a generated struct from an object and nothing else (#64)\n\nA generated struct also read a JSON array by position, as serde's derive\ndoes, which no JSON Schema object describes. Inside an untagged union that\nlet an object branch take a list meant for a later list branch: `[\"Ada\"]`\nbecame `{name: \"Ada\"}`, and the same happened one level down in nested lists\nand shared members.\n\nThe hand-written struct visitor drops its `visit_seq`. Under the derive\nstrategy a struct's `Deserialize` derives on a private copy declared remote\nto it, read through `support::Object`, which refuses a sequence with the same\nmessage. Lenient decoding already read structs from objects alone.\n\nCloses #60.",
          "timestamp": "2026-10-19T02:26:47+02:00",
          "tree_id": "8a1cdb54fab43a76ba2f8dde7d70029188ae10a9",
          "url": "https://github.com/romnn/progeny/commit/cf06eccb8511e5e7af418dcf7cb0ce3ba6bcd102"
        },
        "date": 1792369924856,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2998.037759780884,
            "range": "± 0.8",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1252.1484375,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 334.8450517654419,
            "range": "± 1.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "efbd57e7396af9bf59457170e1e029568c28764a",
          "message": "fix(shape): read a list beside a union as the list the union admits (#67)\n\nA schema that lists `enum`/`const` values beside its own `anyOf`/`oneOf`\nwas generated as the union's type alone, and the list was dropped without\na report: `{enum: [a], anyOf: [{const: a}, {type: integer}]}` read `7`.\n\nThe merged view now narrows such a list to the values the union admits,\njudged exactly from `type`, `enum`, `const`, the boolean schemas and nested\nunions, with `oneOf`'s exactly-one rule and numbers compared by value. The\nschema reads as that list. Where the union is one branch and perhaps\n`null` and admits listed values alone, as OpenAPI 3.0 writes a nullable\nreference to an enum, the union is kept with its reference, and `null`\nis counted once. A value that cannot be checked, or a list of objects, is\nkept and reported, and an empty intersection admits nothing. An empty\n`enum` is read as no list.\n\nCloses #61.",
          "timestamp": "2026-10-19T04:19:08+02:00",
          "tree_id": "f35311f22b631fcd9dbd35bcd14c94ba390fc90d",
          "url": "https://github.com/romnn/progeny/commit/efbd57e7396af9bf59457170e1e029568c28764a"
        },
        "date": 1792376688049,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3000.9921875,
            "range": "± 2.5",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1251.609375,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 335.5052080154419,
            "range": "± 1.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "8af64c22ce56e4ec8e42d8ad5f10dcd3e3f4721e",
          "message": "fix(shape): stop reporting a zero lower bound spelled as a float (#68)\n\n`minimum: 0.0` on an integer, the way schemars writes every bound, was\nreported as a `minimum` the generated `u64` does not express, although it\nexpresses exactly that. A bound now counts as zero by its text, so `0.0`,\n`-0.0` and `0e0` are zero. Under `exact-numbers` a bound like `1e-400`\nkeeps its text and is still reported; without it `serde_json` has already\nread it as `0.0`, and the loader reports it as an inexact number.\n\nCloses #65.",
          "timestamp": "2026-10-19T04:35:10+02:00",
          "tree_id": "89e18d808396a3bffe0721867f0fe54c4c094dc7",
          "url": "https://github.com/romnn/progeny/commit/8af64c22ce56e4ec8e42d8ad5f10dcd3e3f4721e"
        },
        "date": 1792377548571,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3000.576822280884,
            "range": "± 6.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1255.294270515442,
            "range": "± 2.8",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 334.1263017654419,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "9be5911d02bf244fd50a448f82b4666d2afe6e3f",
          "message": "feat(shape): size integers by their format, opt-in (#69)\n\n`[formats] integers = \"by-format\"` gives an integer whose `format` names a\nwidth (`int8` through `int64`, `uint8` through `uint64`, `uint`) that Rust\ntype, when every value its bounds and listed values admit fits it.\nA format progeny does not know, parts that disagree, or a bound or listed\nvalue outside the width keep the wide type and are reported.\nThe default stays `i64`/`u64`.\n\nBounds now live in the merged view as exact values, so a bound equal to its\ntype's range end is no longer reported as unexpressed.\n\nCloses #66",
          "timestamp": "2026-10-19T12:14:40+02:00",
          "tree_id": "fe9deb1c3bfda322b5e955132b9cc662fcb89b1d",
          "url": "https://github.com/romnn/progeny/commit/9be5911d02bf244fd50a448f82b4666d2afe6e3f"
        },
        "date": 1792405197522,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3000.513020515442,
            "range": "± 3.6",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1249.9401035308838,
            "range": "± 0.7",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 334.6822910308838,
            "range": "± 1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "7f17ea17a499d843b514d36326edd5a72a73af80",
          "message": "fix(bundle): read a definition another namespace repeats as one type (#72)\n\nA name two namespaces of a bundle define was reported as\n`colliding-type-name` even when both definitions are the same schema, as\ncodex's app-server bundle writes `AbsolutePathBuf` and `RequestId` in\n`/definitions/v2` and `/definitions`.\n\nA later definition equal to the first once `title`, `description`,\n`$comment` and `examples` are set aside wherever a schema sits, read by\nthe same draft, is now that schema, and nothing is reported. Its own `$id`\nis set aside too where neither definition holds a reference. Every schema\nof the repeat maps onto the one at the same place in the first\ndefinition, so a `$ref` to it by pointer, `$id` or anchor reaches one\ntype, chains of repeats settle on one schema, and a name first defined\ninside a repeat names that schema. A definition that differs in anything\nelse is still reported.\n\nCloses #70",
          "timestamp": "2026-10-19T16:25:10+02:00",
          "tree_id": "04683cf1d680eec2e0ac9ebdccfaba293c46b3cf",
          "url": "https://github.com/romnn/progeny/commit/7f17ea17a499d843b514d36326edd5a72a73af80"
        },
        "date": 1792420211943,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3002.423176765442,
            "range": "± 3.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1251.8046875,
            "range": "± 1.6",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 334.16796875,
            "range": "± 0.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "363c8e3fa6b4d53585629091b58b90f991167553",
          "message": "fix(shape): read a nested anyOf before another branch as its own branches (#73)\n\nA nested union that was a branch of another, but not the last, made the\nouter union `wild-union`: the type generated for the nested union holds\nevery payload its branches do not fit, so it took the payloads of every\nbranch after it.\n\nA nested `anyOf` that declares nothing beside its branches admits exactly\nwhat they do. Where the outer union would otherwise degrade for want of a\ntag, it is now matched again with every such nested `anyOf` read as its\nbranches, in order, and a `null` among them makes the outer union\noptional. The nested union keeps its own type wherever it is referenced\non its own. A nested `oneOf` is not spread, because it refuses a payload\ntwo of its branches admit, and neither is one with a discriminator, a\n`type` or any other keyword beside its branches. Ambiguity checks count a\n`null` a spread lifts as making a member optional.\n\nCorpus: wild-union occurrences fall in runway, qdrant, lithic, logfire,\nopenai and opensearch.\n\nCloses #71",
          "timestamp": "2026-10-19T18:13:16+02:00",
          "tree_id": "d421c697ffb64d236e2239712fcb58a66176fb98",
          "url": "https://github.com/romnn/progeny/commit/363c8e3fa6b4d53585629091b58b90f991167553"
        },
        "date": 1792426749530,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3003.46484375,
            "range": "± 2.7",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1251.3307285308838,
            "range": "± 2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 335.32421875,
            "range": "± 2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "4b9686e02aabe8a026a0a7e807233a2db720135b",
          "message": "fix(shape): settle a tagged union that a null branch makes optional (#75)\n\nA `null` branch wraps a tagged union in an `Option`, and the settlement\npass in `shape::discriminate` only looked for a union stored as a shape\nof its own, so the wrapped union kept its provisional consumed tag while\nits variants still declared the property. Strict decoding read a valid\n`{\"kind\": \"a\", ...}` into the fallback, and lenient decoding lost the tag.\n\nThe pass now settles a tagged union inside any number of inline `Option`s\nlike any other: consumed, carried or demoted. The guard that kept a\nnested-union spread from producing one is gone.\n\nCorpus: clerk, deepinfra, langsmith and posthog report the variants\nseveral settled unions share; cloudflare's two env-var maps, whose\nvariants are nullable objects that can hold no tag, are demoted.\n\nCloses #74",
          "timestamp": "2026-10-19T20:31:11+02:00",
          "tree_id": "467a1e330cfb3fd20ad4db627840448050ce64bc",
          "url": "https://github.com/romnn/progeny/commit/4b9686e02aabe8a026a0a7e807233a2db720135b"
        },
        "date": 1792435021642,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3007.76171875,
            "range": "± 5.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1251.69921875,
            "range": "± 1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 334.9908847808838,
            "range": "± 1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "e9e1fef8ddd3dcd4592366cee6654b1b730e43e2",
          "message": "fix(shape): tell closed union branches apart by a required member's listed values (#79)\n\n* feat(shape): tell closed branches apart by a required member that partitions them\n\nA union of closed objects that each require `type` from a list of their\nown, where several list `string`, degraded to `wild-union`: the generated\nenum for `type` is open, so by shape alone a branch listing `string` reads\n`{\"type\": \"number\"}` as itself. MCP's elicitation schemas are written so.\n\nSuch a union is now a carried-tag union whose variants may share a value.\nA payload is tried, in order, against the variants that list its value of\nthe member, and kept in the open arm where none reads it, in the strict\ndispatcher and the lenient decoder alike. Among the variants sharing a\nvalue, an earlier one may not read a later one's payloads, judged with\nthe member set aside, and an earlier closed struct whose shared members\nare the same schemas as the later one's reads its payloads as the later\none would. The variants are named after their types. A union with a\ndeclared or inherited discriminator is read by it instead.\n\nCorpus: wild-union occurrences fall in cloudflare (56 to 54), klaviyo (48\nto 42) and vapi (62 to 59). A cloudflare default that names no variant is\nnow reported and dropped.\n\nCloses #76\n\n* fix(shape): list a branch's own tag values, and check every variant sharing one\n\nA branch's values of the partitioning member came from its `enum` alone,\nso `{enum: [a, b], const: a}` was tried for `b`. They are now what the\nschema admits: an `enum` narrowed by a `const`, and no reading at all for\na list the merged view could not narrow, a union or a `null`.\n\nDefault and example validation, and the payload harness's expectation,\nlooked at the first variant a tag names; they now take any variant that\nlists it, the expectation in the order the decoders try them.\n\n* fix(shape): prove a partitioned branch refuses a later one only by what that one guarantees\n\nThe rejection test the partition borrowed took a member a later branch\ndoes not declare to be absent from its payloads, though an open branch\nadmits it, so a closed earlier branch's open enum could take a later\nopen branch's payload. The partition now credits only what the later\nschema guarantees: a member it requires is on every payload, and one a\nclosed schema does not declare is on none.\n\nA member's listed values are intersected over every schema it merges,\nso `allOf: [{const: b}, {const: a}]` lists nothing rather than `b`.\n\nCorpus: the cloudflare and klaviyo unions the weaker test typed degrade\nagain.\n\n* fix(shape): keep a partition's values to what a union beside them narrows them to\n\nThe values were intersected over a member's schemas, which restored\nvalues the merged view had narrowed away by a union beside the list.\nThey are now also intersected with the merged view, and a member any of\nwhose schemas is a union lists none.\n\n* fix(shape): list no partition values for a member whose type admits no string\n\nA member typed `integer` that lists strings admits nothing, but its\nlisted strings still put its branch in their groups.\n\n* refactor(shape): judge a partition's values by what the member's schema admits\n\nEach listed string is kept only where every schema the member merges\nadmits it, by the exact admission the list narrowing already uses, and a\nvalue that admission cannot settle refuses the partition. This replaces\nthe hand-written intersections, and reads a list a union narrows as the\nvalues it narrows it to.\n\n* fix(shape): prove two members disjoint by kind only where the earlier lists no values\n\nA member that lists values may be generated as a string enum whatever\nits `type` says, so its declared kind proves nothing about what it reads.\n\n* fix(shape): partition only plain closed branches, proved by their schemas\n\nThe partition leaned on analyses that do not follow the generated types\nclosely enough to prove anything: a branch's whole-payload reading, kinds\ninferred from `type`, merged views of several schemas and a truncated\n`allOf`. It now reads only plain closed objects: one schema with\n`additionalProperties: false` and no keyword beside its members that\nadmits or refuses anything else, whose tag member is one schema too. An\nearlier branch is faithful to a later one only where every member they\nshare is the same schema, and refuses it only where a member one\nrequires is one the other cannot carry, as far as members that are plain\nclosed objects themselves.\n\nA payload no variant listing its value reads is kept in the open arm,\nhowever many variants list it, in the strict and the lenient decoder.\n\n* fix(shape): read a partition member as written, and share a tag only where values repeat\n\nA member's values are read from the schema the branch writes for it,\nfollowed through its `$ref`s, and a member that combines schemas there\nor lists an empty `enum` has none, so an `allOf` too long to merge or an\n`enum` that admits nothing cannot widen them. A nested object is plain\nonly with `type: object`, because without it it admits `null` too.\nA partition whose values no two branches share is a tag like any other.\n\n* fix(shape): partition only where a value is shared, and see a truncated key as more than one schema\n\nA partition whose values no two branches share changed nothing worth\nhaving and could still reject a payload the degraded union kept, so it\nis declined. The walk along a member's references inspects the schema it\nends at, however far that is.\n\n`key_of` keeps the schema it starts from among the parts of a key whose\nexpansion it cut short, so a branch that lost schemas to the cap never\nlooks like the one closed object it kept.\n\n* fix(shape): partition only branches that reference nothing, and tags without a dynamic reference\n\n* fix(shape): keep a schema writing $dynamicRef beside $ref in its key",
          "timestamp": "2026-10-20T00:03:11+02:00",
          "tree_id": "0f5a416e7fd642c240d6726a597d81887b440d0f",
          "url": "https://github.com/romnn/progeny/commit/e9e1fef8ddd3dcd4592366cee6654b1b730e43e2"
        },
        "date": 1792447636379,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3002.450520515442,
            "range": "± 3.4",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1253.872395515442,
            "range": "± 1.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 336.6940097808838,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "ab470d229bad4777b3ac6875231015661df76b4c",
          "message": "feat(render): let the caller leave the document's prose out of doc comments (#80)\n\n* feat(shape): tell closed branches apart by a required member that partitions them\n\nA union of closed objects that each require `type` from a list of their\nown, where several list `string`, degraded to `wild-union`: the generated\nenum for `type` is open, so by shape alone a branch listing `string` reads\n`{\"type\": \"number\"}` as itself. MCP's elicitation schemas are written so.\n\nSuch a union is now a carried-tag union whose variants may share a value.\nA payload is tried, in order, against the variants that list its value of\nthe member, and kept in the open arm where none reads it, in the strict\ndispatcher and the lenient decoder alike. Among the variants sharing a\nvalue, an earlier one may not read a later one's payloads, judged with\nthe member set aside, and an earlier closed struct whose shared members\nare the same schemas as the later one's reads its payloads as the later\none would. The variants are named after their types. A union with a\ndeclared or inherited discriminator is read by it instead.\n\nCorpus: wild-union occurrences fall in cloudflare (56 to 54), klaviyo (48\nto 42) and vapi (62 to 59). A cloudflare default that names no variant is\nnow reported and dropped.\n\nCloses #76\n\n* fix(shape): list a branch's own tag values, and check every variant sharing one\n\nA branch's values of the partitioning member came from its `enum` alone,\nso `{enum: [a, b], const: a}` was tried for `b`. They are now what the\nschema admits: an `enum` narrowed by a `const`, and no reading at all for\na list the merged view could not narrow, a union or a `null`.\n\nDefault and example validation, and the payload harness's expectation,\nlooked at the first variant a tag names; they now take any variant that\nlists it, the expectation in the order the decoders try them.\n\n* fix(shape): prove a partitioned branch refuses a later one only by what that one guarantees\n\nThe rejection test the partition borrowed took a member a later branch\ndoes not declare to be absent from its payloads, though an open branch\nadmits it, so a closed earlier branch's open enum could take a later\nopen branch's payload. The partition now credits only what the later\nschema guarantees: a member it requires is on every payload, and one a\nclosed schema does not declare is on none.\n\nA member's listed values are intersected over every schema it merges,\nso `allOf: [{const: b}, {const: a}]` lists nothing rather than `b`.\n\nCorpus: the cloudflare and klaviyo unions the weaker test typed degrade\nagain.\n\n* fix(shape): keep a partition's values to what a union beside them narrows them to\n\nThe values were intersected over a member's schemas, which restored\nvalues the merged view had narrowed away by a union beside the list.\nThey are now also intersected with the merged view, and a member any of\nwhose schemas is a union lists none.\n\n* fix(shape): list no partition values for a member whose type admits no string\n\nA member typed `integer` that lists strings admits nothing, but its\nlisted strings still put its branch in their groups.\n\n* refactor(shape): judge a partition's values by what the member's schema admits\n\nEach listed string is kept only where every schema the member merges\nadmits it, by the exact admission the list narrowing already uses, and a\nvalue that admission cannot settle refuses the partition. This replaces\nthe hand-written intersections, and reads a list a union narrows as the\nvalues it narrows it to.\n\n* fix(shape): prove two members disjoint by kind only where the earlier lists no values\n\nA member that lists values may be generated as a string enum whatever\nits `type` says, so its declared kind proves nothing about what it reads.\n\n* fix(shape): partition only plain closed branches, proved by their schemas\n\nThe partition leaned on analyses that do not follow the generated types\nclosely enough to prove anything: a branch's whole-payload reading, kinds\ninferred from `type`, merged views of several schemas and a truncated\n`allOf`. It now reads only plain closed objects: one schema with\n`additionalProperties: false` and no keyword beside its members that\nadmits or refuses anything else, whose tag member is one schema too. An\nearlier branch is faithful to a later one only where every member they\nshare is the same schema, and refuses it only where a member one\nrequires is one the other cannot carry, as far as members that are plain\nclosed objects themselves.\n\nA payload no variant listing its value reads is kept in the open arm,\nhowever many variants list it, in the strict and the lenient decoder.\n\n* fix(shape): read a partition member as written, and share a tag only where values repeat\n\nA member's values are read from the schema the branch writes for it,\nfollowed through its `$ref`s, and a member that combines schemas there\nor lists an empty `enum` has none, so an `allOf` too long to merge or an\n`enum` that admits nothing cannot widen them. A nested object is plain\nonly with `type: object`, because without it it admits `null` too.\nA partition whose values no two branches share is a tag like any other.\n\n* fix(shape): partition only where a value is shared, and see a truncated key as more than one schema\n\nA partition whose values no two branches share changed nothing worth\nhaving and could still reject a payload the degraded union kept, so it\nis declined. The walk along a member's references inspects the schema it\nends at, however far that is.\n\n`key_of` keeps the schema it starts from among the parts of a key whose\nexpansion it cut short, so a branch that lost schemas to the cap never\nlooks like the one closed object it kept.\n\n* fix(shape): partition only branches that reference nothing, and tags without a dynamic reference\n\n* fix(shape): keep a schema writing $dynamicRef beside $ref in its key\n\n* feat(render): let the caller leave the document's prose out of doc comments\n\nCloses #78\n\n* fix(render): keep a type's deprecation and a capture's note with the document's prose off",
          "timestamp": "2026-10-20T01:24:23+02:00",
          "tree_id": "6cd492e41927bed56ab4ea565c14501e3c2b43b8",
          "url": "https://github.com/romnn/progeny/commit/ab470d229bad4777b3ac6875231015661df76b4c"
        },
        "date": 1792452596108,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3002.96875,
            "range": "± 1.9",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1247.91015625,
            "range": "± 1.5",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 336.5546875,
            "range": "± 0",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "43be2e4d4c25c81da0fd45fafe1847f838f0bdcf",
          "message": "fix(shape): judge a union member by the kind its generated type reads (#82)\n\n* feat(shape): tell closed branches apart by a required member that partitions them\n\nA union of closed objects that each require `type` from a list of their\nown, where several list `string`, degraded to `wild-union`: the generated\nenum for `type` is open, so by shape alone a branch listing `string` reads\n`{\"type\": \"number\"}` as itself. MCP's elicitation schemas are written so.\n\nSuch a union is now a carried-tag union whose variants may share a value.\nA payload is tried, in order, against the variants that list its value of\nthe member, and kept in the open arm where none reads it, in the strict\ndispatcher and the lenient decoder alike. Among the variants sharing a\nvalue, an earlier one may not read a later one's payloads, judged with\nthe member set aside, and an earlier closed struct whose shared members\nare the same schemas as the later one's reads its payloads as the later\none would. The variants are named after their types. A union with a\ndeclared or inherited discriminator is read by it instead.\n\nCorpus: wild-union occurrences fall in cloudflare (56 to 54), klaviyo (48\nto 42) and vapi (62 to 59). A cloudflare default that names no variant is\nnow reported and dropped.\n\nCloses #76\n\n* fix(shape): list a branch's own tag values, and check every variant sharing one\n\nA branch's values of the partitioning member came from its `enum` alone,\nso `{enum: [a, b], const: a}` was tried for `b`. They are now what the\nschema admits: an `enum` narrowed by a `const`, and no reading at all for\na list the merged view could not narrow, a union or a `null`.\n\nDefault and example validation, and the payload harness's expectation,\nlooked at the first variant a tag names; they now take any variant that\nlists it, the expectation in the order the decoders try them.\n\n* fix(shape): prove a partitioned branch refuses a later one only by what that one guarantees\n\nThe rejection test the partition borrowed took a member a later branch\ndoes not declare to be absent from its payloads, though an open branch\nadmits it, so a closed earlier branch's open enum could take a later\nopen branch's payload. The partition now credits only what the later\nschema guarantees: a member it requires is on every payload, and one a\nclosed schema does not declare is on none.\n\nA member's listed values are intersected over every schema it merges,\nso `allOf: [{const: b}, {const: a}]` lists nothing rather than `b`.\n\nCorpus: the cloudflare and klaviyo unions the weaker test typed degrade\nagain.\n\n* fix(shape): keep a partition's values to what a union beside them narrows them to\n\nThe values were intersected over a member's schemas, which restored\nvalues the merged view had narrowed away by a union beside the list.\nThey are now also intersected with the merged view, and a member any of\nwhose schemas is a union lists none.\n\n* fix(shape): list no partition values for a member whose type admits no string\n\nA member typed `integer` that lists strings admits nothing, but its\nlisted strings still put its branch in their groups.\n\n* refactor(shape): judge a partition's values by what the member's schema admits\n\nEach listed string is kept only where every schema the member merges\nadmits it, by the exact admission the list narrowing already uses, and a\nvalue that admission cannot settle refuses the partition. This replaces\nthe hand-written intersections, and reads a list a union narrows as the\nvalues it narrows it to.\n\n* fix(shape): prove two members disjoint by kind only where the earlier lists no values\n\nA member that lists values may be generated as a string enum whatever\nits `type` says, so its declared kind proves nothing about what it reads.\n\n* fix(shape): partition only plain closed branches, proved by their schemas\n\nThe partition leaned on analyses that do not follow the generated types\nclosely enough to prove anything: a branch's whole-payload reading, kinds\ninferred from `type`, merged views of several schemas and a truncated\n`allOf`. It now reads only plain closed objects: one schema with\n`additionalProperties: false` and no keyword beside its members that\nadmits or refuses anything else, whose tag member is one schema too. An\nearlier branch is faithful to a later one only where every member they\nshare is the same schema, and refuses it only where a member one\nrequires is one the other cannot carry, as far as members that are plain\nclosed objects themselves.\n\nA payload no variant listing its value reads is kept in the open arm,\nhowever many variants list it, in the strict and the lenient decoder.\n\n* fix(shape): read a partition member as written, and share a tag only where values repeat\n\nA member's values are read from the schema the branch writes for it,\nfollowed through its `$ref`s, and a member that combines schemas there\nor lists an empty `enum` has none, so an `allOf` too long to merge or an\n`enum` that admits nothing cannot widen them. A nested object is plain\nonly with `type: object`, because without it it admits `null` too.\nA partition whose values no two branches share is a tag like any other.\n\n* fix(shape): partition only where a value is shared, and see a truncated key as more than one schema\n\nA partition whose values no two branches share changed nothing worth\nhaving and could still reject a payload the degraded union kept, so it\nis declined. The walk along a member's references inspects the schema it\nends at, however far that is.\n\n`key_of` keeps the schema it starts from among the parts of a key whose\nexpansion it cut short, so a branch that lost schemas to the cap never\nlooks like the one closed object it kept.\n\n* fix(shape): partition only branches that reference nothing, and tags without a dynamic reference\n\n* fix(shape): keep a schema writing $dynamicRef beside $ref in its key\n\n* feat(render): let the caller leave the document's prose out of doc comments\n\nCloses #78\n\n* fix(render): keep a type's deprecation and a capture's note with the document's prose off\n\n* fix(shape): judge a union member by the kind its generated type reads\n\nCloses #77\n\n* fix(shape): read a member's `type: file` as the string it becomes",
          "timestamp": "2026-10-20T02:50:30+02:00",
          "tree_id": "7b4030ad15b6fa1e410180de3d711b9779edbd45",
          "url": "https://github.com/romnn/progeny/commit/43be2e4d4c25c81da0fd45fafe1847f838f0bdcf"
        },
        "date": 1792457862019,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2688.899739265442,
            "range": "± 2.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1051.454426765442,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 230.0625,
            "range": "± 0.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "085bbb6540e381f5935e63f3cbdd7bb01be7e3bb",
          "message": "fix(ci): run each check once per commit, and skip pull request edits that change no base (#84)",
          "timestamp": "2026-10-20T03:51:19+02:00",
          "tree_id": "5daf4d663451458480d69fe884fea7f0da24f48e",
          "url": "https://github.com/romnn/progeny/commit/085bbb6540e381f5935e63f3cbdd7bb01be7e3bb"
        },
        "date": 1792461384439,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2689.483072280884,
            "range": "± 1.6",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1052.516926765442,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 230.0651035308838,
            "range": "± 0.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "78995a0cac32dba9c639f8fb262a01acd841ba41",
          "message": "fix(resolve): read a pointer inside a nested $id against that scope where it names a schema there (#85)\n\nCloses #81",
          "timestamp": "2026-10-20T04:35:47+02:00",
          "tree_id": "88912d814611362a4967bfd439bfb7a26f48cd75",
          "url": "https://github.com/romnn/progeny/commit/78995a0cac32dba9c639f8fb262a01acd841ba41"
        },
        "date": 1792464031163,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2998.052083015442,
            "range": "± 0.8",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1253.0390625,
            "range": "± 3.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 335.32421875,
            "range": "± 1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "2c04aca2393450e2d32098bc872eeb79fef6cae4",
          "message": "ci(bench): draw the compile-cost chart with benchtrail (#83)\n\n* ci(bench): draw the compile-cost chart with benchtrail\n\nThe deploy job installs a pinned, checksummed benchtrail release over the\npage github-action-benchmark committed beside the history, and fills its\nsettings from `.github/benchtrail.json`, which splits each benchmark name\ninto its document, strategy, and metric.\n\n* ci(bench): escape every angle bracket in the chart settings\n\n* ci(bench): install the chart page with the benchtrail action\n\nThe deploy job now hands its settings to `romnn/benchtrail`, which\ninstalls the page and checks them, in place of downloading the release\nand rewriting its markup in a script.\n\n* ci(bench): deploy the chart with benchtrail's Pages workflow\n\nThe deploy job becomes a call to `romnn/benchtrail`'s reusable workflow\nwith progeny's path and settings, which checks out the history, installs\nthe page, and deploys it.\n\n* ci(bench): deploy the chart with benchtrail 0.3.0, reading the history from gh-pages",
          "timestamp": "2026-10-20T04:36:46+02:00",
          "tree_id": "844f3536ada4dbb23e550c46f66f2c37ddc494d5",
          "url": "https://github.com/romnn/progeny/commit/2c04aca2393450e2d32098bc872eeb79fef6cae4"
        },
        "date": 1792464358757,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3000.798176765442,
            "range": "± 1.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1249.8671875,
            "range": "± 1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 336.6979160308838,
            "range": "± 2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "a5858462ca5f401524fcd8412e0b0668a964f3b2",
          "message": "fix(support): keep a number no 64-bit integer holds as its digits through the buffer (#87)\n\nCloses #86",
          "timestamp": "2026-10-20T06:09:35+02:00",
          "tree_id": "0f3eec2974233cea80fb3d9c24706baf254cd5e9",
          "url": "https://github.com/romnn/progeny/commit/a5858462ca5f401524fcd8412e0b0668a964f3b2"
        },
        "date": 1792469703812,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3005.7421875,
            "range": "± 1.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1249.84765625,
            "range": "± 1.9",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 335.40625,
            "range": "± 0.9",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "e87a00e8df12f3184f4021cd5651d0a53aa831e5",
          "message": "fix(api): send a multipart member that is a string enum or a named scalar as text (#100)\n\n* fix(support): keep a number no 64-bit integer holds as its digits through the buffer\n\nCloses #86\n\n* fix(api): send a multipart member that is a string enum or a named scalar as text\n\nCloses #88",
          "timestamp": "2026-10-20T12:57:45+02:00",
          "tree_id": "e207d2d1178e025aa3b1b4d90f8edf1b8452ecbc",
          "url": "https://github.com/romnn/progeny/commit/e87a00e8df12f3184f4021cd5651d0a53aa831e5"
        },
        "date": 1792494182264,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3001.733072280884,
            "range": "± 1.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1251.8893222808838,
            "range": "± 1.9",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 335.5234375,
            "range": "± 1.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "b2e2ad076751525a37b2b38f98783eacbdafa96e",
          "message": "fix(support): read a cookie parameter from every Cookie header field (#101)\n\n* fix(support): keep a number no 64-bit integer holds as its digits through the buffer\n\nCloses #86\n\n* fix(api): send a multipart member that is a string enum or a named scalar as text\n\nCloses #88\n\n* fix(support): read a cookie parameter from every Cookie header field\n\nCloses #94",
          "timestamp": "2026-10-20T12:57:57+02:00",
          "tree_id": "4136ab8e3a18248451a57337a521cc5c9ab45465",
          "url": "https://github.com/romnn/progeny/commit/b2e2ad076751525a37b2b38f98783eacbdafa96e"
        },
        "date": 1792494542807,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3002.24609375,
            "range": "± 1.9",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1249.984375,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 335.4791660308838,
            "range": "± 1.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "7aff06d7d828f69659d64b90a9db592c5444ec79",
          "message": "fix(server): send a JSON null response as JSON rather than an empty body (#102)\n\n* fix(support): keep a number no 64-bit integer holds as its digits through the buffer\n\nCloses #86\n\n* fix(api): send a multipart member that is a string enum or a named scalar as text\n\nCloses #88\n\n* fix(support): read a cookie parameter from every Cookie header field\n\nCloses #94\n\n* fix(server): send a JSON null response as JSON rather than an empty body\n\nCloses #95",
          "timestamp": "2026-10-20T12:58:09+02:00",
          "tree_id": "b607b281bc7340832185625d110f8f6bf2a480e0",
          "url": "https://github.com/romnn/progeny/commit/7aff06d7d828f69659d64b90a9db592c5444ec79"
        },
        "date": 1792495028764,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2689.622395515442,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1051.8580722808838,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 230.875,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "f7c7b74f89920a92cd298beb4e002c51f9ebf573",
          "message": "fix(support): buffer a number as its digits only where a float would change it (#104)",
          "timestamp": "2026-10-20T16:06:09+02:00",
          "tree_id": "fd1a06c701847326e04382b26d5c14decf77155f",
          "url": "https://github.com/romnn/progeny/commit/f7c7b74f89920a92cd298beb4e002c51f9ebf573"
        },
        "date": 1792505549997,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2689.212239265442,
            "range": "± 1.5",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1052.55859375,
            "range": "± 0.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 230.8138017654419,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "0e125b0e34a59e0b9a3d775cd88d712bad148a3d",
          "message": "fix(support): keep allowReserved query values intact between client and server (#103)\n\n* fix(support): keep a number no 64-bit integer holds as its digits through the buffer\n\nCloses #86\n\n* fix(api): send a multipart member that is a string enum or a named scalar as text\n\nCloses #88\n\n* fix(support): read a cookie parameter from every Cookie header field\n\nCloses #94\n\n* fix(server): send a JSON null response as JSON rather than an empty body\n\nCloses #95\n\n* fix(support): keep allowReserved query values intact between client and server\n\nCloses #93\n\n* fix(support): escape the reserved characters a query cannot carry under allowReserved",
          "timestamp": "2026-10-20T21:14:19+02:00",
          "tree_id": "f87b17459752c74263107fa027b716950591262f",
          "url": "https://github.com/romnn/progeny/commit/0e125b0e34a59e0b9a3d775cd88d712bad148a3d"
        },
        "date": 1792524053179,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2690.979166030884,
            "range": "± 0.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1052.177083015442,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 231.00390625,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "3439f1a8848b0db36e8daf1b9abf923ad7cc6422",
          "message": "fix(support): read each text-assembled member by the type serde asks it for (#106)\n\n* fix(support): keep a number no 64-bit integer holds as its digits through the buffer\n\nCloses #86\n\n* fix(api): send a multipart member that is a string enum or a named scalar as text\n\nCloses #88\n\n* fix(support): read a cookie parameter from every Cookie header field\n\nCloses #94\n\n* fix(server): send a JSON null response as JSON rather than an empty body\n\nCloses #95\n\n* fix(support): keep allowReserved query values intact between client and server\n\nCloses #93\n\n* fix(support): escape the reserved characters a query cannot carry under allowReserved\n\n* fix(support): read each text-assembled member by the type serde asks it for\n\nCloses #91\n\n* fix(support): keep string members as text by their declared type instead of by request\n\n* fix(api): keep only one list level of strings as text\n\n* fix(api): read a member's alias of a string list as text\n\n* fix(server): name the string members to the body readers instead of shipping a spec field",
          "timestamp": "2026-10-20T21:14:37+02:00",
          "tree_id": "801d7e2bd246ab3422c18611413fb382b540dd03",
          "url": "https://github.com/romnn/progeny/commit/3439f1a8848b0db36e8daf1b9abf923ad7cc6422"
        },
        "date": 1792524522487,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3001.4609375,
            "range": "± 1.8",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1251.298176765442,
            "range": "± 1.7",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 335.5130205154419,
            "range": "± 0.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "b884ea09158a2e5af9a79c02b51f71ed501a7eee",
          "message": "fix(server): accept every content type a wildcard-only request body admits (#109)\n\n* fix(support): keep a number no 64-bit integer holds as its digits through the buffer\n\nCloses #86\n\n* fix(api): send a multipart member that is a string enum or a named scalar as text\n\nCloses #88\n\n* fix(support): read a cookie parameter from every Cookie header field\n\nCloses #94\n\n* fix(server): send a JSON null response as JSON rather than an empty body\n\nCloses #95\n\n* fix(support): keep allowReserved query values intact between client and server\n\nCloses #93\n\n* fix(support): escape the reserved characters a query cannot carry under allowReserved\n\n* fix(support): read each text-assembled member by the type serde asks it for\n\nCloses #91\n\n* fix(support): keep string members as text by their declared type instead of by request\n\n* fix(api): keep only one list level of strings as text\n\n* fix(api): read a member's alias of a string list as text\n\n* fix(server): accept every content type a wildcard-only request body admits\n\nCloses #92\n\n* fix(server): admit the type the generated client sends for a wildcard body\n\n* fix(server): name the string members to the body readers instead of shipping a spec field",
          "timestamp": "2026-10-20T21:14:52+02:00",
          "tree_id": "ae4e14be8dbb6f81f11e1b03c3289c4e58973ad6",
          "url": "https://github.com/romnn/progeny/commit/b884ea09158a2e5af9a79c02b51f71ed501a7eee"
        },
        "date": 1792524974050,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2690.9296875,
            "range": "± 1.5",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1053.8515625,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 230.9544267654419,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "2ede4cd6827573a60c0b145399d6ac8ef85b1ace",
          "message": "fix(ci): stop running on pull request edits (#107)\n\n* fix(ci): stop running on pull request edits, whose skipped jobs hid real results\n\n* fix(ci): say what dropping edited costs",
          "timestamp": "2026-10-20T21:14:57+02:00",
          "tree_id": "970fa2c85ee44aded1737962d0bd3641fcc5bf35",
          "url": "https://github.com/romnn/progeny/commit/2ede4cd6827573a60c0b145399d6ac8ef85b1ace"
        },
        "date": 1792525345846,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3002.720051765442,
            "range": "± 2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1250.618489265442,
            "range": "± 1.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 338.0598955154419,
            "range": "± 2.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "fce748e75230dac424bd62a4a32de9cb82dc8ef4",
          "message": "docs(site): publish a documentation website with the benchmarks beside it (#110)\n\n* docs(site): add a Hugo documentation site\n\nThe hugo-book site under docs/ covers what progeny is, a quick start for\nthe CLI and a build script, every progeny.toml key, the generated code and\nits soundness rule, diagnostics, and the conformance corpus, and links the\nbenchmark dashboard at /bench/. `task docs:build` and `task docs:serve`\nbuild and serve it; the rustdoc preview moves to `task docs:cargo`.\n\n* ci(pages): deploy the docs site with the benchmark dashboard at /bench/\n\nThe pages workflow builds the site and installs the benchtrail dashboard\ninto it, and the bench workflow deploys that combined site after recording\nthe history instead of benchtrail's chart-only page, so /bench/ keeps\nworking. A pull request that touches the site builds it without deploying.\n\n* ci(pages): build and deploy from main alone, as the sibling repos do\n\n* docs(site): correct strict decoding, read forms, package keys and corpus gates",
          "timestamp": "2026-10-20T21:15:02+02:00",
          "tree_id": "3139d86d89390f814f2ffc40528a1178e46f354f",
          "url": "https://github.com/romnn/progeny/commit/fce748e75230dac424bd62a4a32de9cb82dc8ef4"
        },
        "date": 1792525669442,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3001.833333015442,
            "range": "± 1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1254.39453125,
            "range": "± 1.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 335.7239580154419,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "9e83a0221ffe3311ed0a92f642357310a89aed82",
          "message": "fix(client): send each operation to the server its path item or operation declares (#111)\n\n* fix(support): keep a number no 64-bit integer holds as its digits through the buffer\n\nCloses #86\n\n* fix(api): send a multipart member that is a string enum or a named scalar as text\n\nCloses #88\n\n* fix(support): read a cookie parameter from every Cookie header field\n\nCloses #94\n\n* fix(server): send a JSON null response as JSON rather than an empty body\n\nCloses #95\n\n* fix(support): keep allowReserved query values intact between client and server\n\nCloses #93\n\n* fix(support): escape the reserved characters a query cannot carry under allowReserved\n\n* fix(support): read each text-assembled member by the type serde asks it for\n\nCloses #91\n\n* fix(support): keep string members as text by their declared type instead of by request\n\n* fix(api): keep only one list level of strings as text\n\n* fix(api): read a member's alias of a string list as text\n\n* fix(server): accept every content type a wildcard-only request body admits\n\nCloses #92\n\n* fix(server): admit the type the generated client sends for a wildcard body\n\n* fix(server): name the string members to the body readers instead of shipping a spec field\n\n* fix(client): send each operation to the server its path item or operation declares\n\nCloses #89\n\n* fix(client): let an operation's server replace only the document's, not the caller's",
          "timestamp": "2026-10-20T23:26:36+02:00",
          "tree_id": "b6178400e5d2251c7f450989326f3dc96b8ef27b",
          "url": "https://github.com/romnn/progeny/commit/9e83a0221ffe3311ed0a92f642357310a89aed82"
        },
        "date": 1792531962074,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3003.3046875,
            "range": "± 2.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1250.481770515442,
            "range": "± 1.7",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 336.3203125,
            "range": "± 1.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "68938910156edf70364101f5d489068215f8b518",
          "message": "fix(server): read object parameters member by member (#112)\n\n* fix(support): keep a number no 64-bit integer holds as its digits through the buffer\n\nCloses #86\n\n* fix(api): send a multipart member that is a string enum or a named scalar as text\n\nCloses #88\n\n* fix(support): read a cookie parameter from every Cookie header field\n\nCloses #94\n\n* fix(server): send a JSON null response as JSON rather than an empty body\n\nCloses #95\n\n* fix(support): keep allowReserved query values intact between client and server\n\nCloses #93\n\n* fix(support): escape the reserved characters a query cannot carry under allowReserved\n\n* fix(support): read each text-assembled member by the type serde asks it for\n\nCloses #91\n\n* fix(support): keep string members as text by their declared type instead of by request\n\n* fix(api): keep only one list level of strings as text\n\n* fix(api): read a member's alias of a string list as text\n\n* fix(server): accept every content type a wildcard-only request body admits\n\nCloses #92\n\n* fix(server): admit the type the generated client sends for a wildcard body\n\n* fix(server): name the string members to the body readers instead of shipping a spec field\n\n* fix(client): send each operation to the server its path item or operation declares\n\nCloses #89\n\n* fix(client): let an operation's server replace only the document's, not the caller's\n\n* fix(server): read object parameters member by member, and rebuild a flat form object\n\nCloses #90",
          "timestamp": "2026-10-21T02:58:43+02:00",
          "tree_id": "dea5263074de3d468fce9b2391c15043582f4629",
          "url": "https://github.com/romnn/progeny/commit/68938910156edf70364101f5d489068215f8b518"
        },
        "date": 1792544657306,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3012.17578125,
            "range": "± 1.4",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1257.78515625,
            "range": "± 1.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 335.67578125,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "985be95aab1d93e701e707e79abfae53ef7df1bd",
          "message": "fix(server): let a ranged response variant carry the status it is answered with (#113)\n\n* fix(support): keep a number no 64-bit integer holds as its digits through the buffer\n\nCloses #86\n\n* fix(api): send a multipart member that is a string enum or a named scalar as text\n\nCloses #88\n\n* fix(support): read a cookie parameter from every Cookie header field\n\nCloses #94\n\n* fix(server): send a JSON null response as JSON rather than an empty body\n\nCloses #95\n\n* fix(support): keep allowReserved query values intact between client and server\n\nCloses #93\n\n* fix(support): escape the reserved characters a query cannot carry under allowReserved\n\n* fix(support): read each text-assembled member by the type serde asks it for\n\nCloses #91\n\n* fix(support): keep string members as text by their declared type instead of by request\n\n* fix(api): keep only one list level of strings as text\n\n* fix(api): read a member's alias of a string list as text\n\n* fix(server): accept every content type a wildcard-only request body admits\n\nCloses #92\n\n* fix(server): admit the type the generated client sends for a wildcard body\n\n* fix(server): name the string members to the body readers instead of shipping a spec field\n\n* fix(client): send each operation to the server its path item or operation declares\n\nCloses #89\n\n* fix(client): let an operation's server replace only the document's, not the caller's\n\n* fix(server): read object parameters member by member, and rebuild a flat form object\n\nCloses #90\n\n* fix(server): let a ranged response variant carry the status it is answered with\n\nCloses #98\n\n* fix(server): refuse a ranged status with an exact arm of its own, and answer the probe's ranged arms",
          "timestamp": "2026-10-21T02:58:56+02:00",
          "tree_id": "91cfaed751449453003a4f6caf5ff1973d08b2ff",
          "url": "https://github.com/romnn/progeny/commit/985be95aab1d93e701e707e79abfae53ef7df1bd"
        },
        "date": 1792544963686,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2699.708333015442,
            "range": "± 1.7",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1082.50390625,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 231.5703125,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "58713eeefb18af000710fe80287d0c107d17b2a1",
          "message": "fix(api): send a parameter declared with JSON content as that document's text (#114)\n\n* fix(support): keep a number no 64-bit integer holds as its digits through the buffer\n\nCloses #86\n\n* fix(api): send a multipart member that is a string enum or a named scalar as text\n\nCloses #88\n\n* fix(support): read a cookie parameter from every Cookie header field\n\nCloses #94\n\n* fix(server): send a JSON null response as JSON rather than an empty body\n\nCloses #95\n\n* fix(support): keep allowReserved query values intact between client and server\n\nCloses #93\n\n* fix(support): escape the reserved characters a query cannot carry under allowReserved\n\n* fix(support): read each text-assembled member by the type serde asks it for\n\nCloses #91\n\n* fix(support): keep string members as text by their declared type instead of by request\n\n* fix(api): keep only one list level of strings as text\n\n* fix(api): read a member's alias of a string list as text\n\n* fix(server): accept every content type a wildcard-only request body admits\n\nCloses #92\n\n* fix(server): admit the type the generated client sends for a wildcard body\n\n* fix(server): name the string members to the body readers instead of shipping a spec field\n\n* fix(client): send each operation to the server its path item or operation declares\n\nCloses #89\n\n* fix(client): let an operation's server replace only the document's, not the caller's\n\n* fix(server): read object parameters member by member, and rebuild a flat form object\n\nCloses #90\n\n* fix(server): let a ranged response variant carry the status it is answered with\n\nCloses #98\n\n* fix(api): send a parameter declared with JSON content as that document's text\n\nCloses #96\n\n* fix(server): refuse a ranged status with an exact arm of its own, and answer the probe's ranged arms\n\n* fix(api): keep a path parameter's content on its style serialization",
          "timestamp": "2026-10-21T04:20:44+02:00",
          "tree_id": "22a618a0c9427fc8ba85441852dcef5a25831b1f",
          "url": "https://github.com/romnn/progeny/commit/58713eeefb18af000710fe80287d0c107d17b2a1"
        },
        "date": 1792549552551,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2698.35546875,
            "range": "± 2.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1080.505208015442,
            "range": "± 1.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 231.6354160308838,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "d08c65d23d6b632f35322c9cd67a21cb6c781b8c",
          "message": "fix(support): honor an explicit non-exploded form style for an object form member (#115)\n\n* fix(support): keep a number no 64-bit integer holds as its digits through the buffer\n\nCloses #86\n\n* fix(api): send a multipart member that is a string enum or a named scalar as text\n\nCloses #88\n\n* fix(support): read a cookie parameter from every Cookie header field\n\nCloses #94\n\n* fix(server): send a JSON null response as JSON rather than an empty body\n\nCloses #95\n\n* fix(support): keep allowReserved query values intact between client and server\n\nCloses #93\n\n* fix(support): escape the reserved characters a query cannot carry under allowReserved\n\n* fix(support): read each text-assembled member by the type serde asks it for\n\nCloses #91\n\n* fix(support): keep string members as text by their declared type instead of by request\n\n* fix(api): keep only one list level of strings as text\n\n* fix(api): read a member's alias of a string list as text\n\n* fix(server): accept every content type a wildcard-only request body admits\n\nCloses #92\n\n* fix(server): admit the type the generated client sends for a wildcard body\n\n* fix(server): name the string members to the body readers instead of shipping a spec field\n\n* fix(client): send each operation to the server its path item or operation declares\n\nCloses #89\n\n* fix(client): let an operation's server replace only the document's, not the caller's\n\n* fix(server): read object parameters member by member, and rebuild a flat form object\n\nCloses #90\n\n* fix(server): let a ranged response variant carry the status it is answered with\n\nCloses #98\n\n* fix(api): send a parameter declared with JSON content as that document's text\n\nCloses #96\n\n* fix(server): refuse a ranged status with an exact arm of its own, and answer the probe's ranged arms\n\n* fix(api): keep a path parameter's content on its style serialization\n\n* fix(support): honor an explicit non-exploded form style for an object member of a form body\n\nCloses #97\n\n* fix(support): re-read a rebuilt form object's members, and flatten only declared objects",
          "timestamp": "2026-10-21T04:21:05+02:00",
          "tree_id": "573249caed9e7a520dc582d25cd00759c07fd82c",
          "url": "https://github.com/romnn/progeny/commit/d08c65d23d6b632f35322c9cd67a21cb6c781b8c"
        },
        "date": 1792549865316,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 3010.184895515442,
            "range": "± 1.8",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1281.7526035308838,
            "range": "± 1.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 336.5442705154419,
            "range": "± 1.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "baf49d4f756a5109623b0e2c3fc07838b42f26c6",
          "message": "fix(server): keep multipart file and json parts as the parser built them (#117)\n\nWhen a multipart body needed the second, re-reading pass, every member\nnot typed as a string was re-read, including the upload objects and\nparsed JSON values the parser had already built. A filename or base64\ncontent spelling a number, or a JSON part's string members, turned into\nnumbers and a valid request was refused with 400.\n\nOnly text parts carry no types, so file and JSON parts now keep their\nvalues. The captured additionalProperties field also no longer gets a\npart or form row: its empty wire name described a member literally\nnamed \"\".",
          "timestamp": "2026-10-30T04:48:26+01:00",
          "tree_id": "f03f55b1540912852cd922d90d1c3239d3b7f2ac",
          "url": "https://github.com/romnn/progeny/commit/baf49d4f756a5109623b0e2c3fc07838b42f26c6"
        },
        "date": 1793332498531,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2701.057291030884,
            "range": "± 2.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1081.125,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 233.3893222808838,
            "range": "± 0.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "c6bce85bb37d0341d5fa766161a58aea3959d6a9",
          "message": "fix(server): refuse a multipart part that carries a header or parameter twice (#118)\n\n* fix(server): keep multipart file and json parts as the parser built them\n\nWhen a multipart body needed the second, re-reading pass, every member\nnot typed as a string was re-read, including the upload objects and\nparsed JSON values the parser had already built. A filename or base64\ncontent spelling a number, or a JSON part's string members, turned into\nnumbers and a valid request was refused with 400.\n\nOnly text parts carry no types, so file and JSON parts now keep their\nvalues. The captured additionalProperties field also no longer gets a\npart or form row: its empty wire name described a member literally\nnamed \"\".\n\n* fix(server): refuse a multipart part that carries a header or parameter twice\n\nA part with two Content-Disposition headers was read by the first, while\nmulter, which axum uses, keeps the last, so a gateway and the generated\nserver could read one body as different members. The same held for a\npart's Content-Type and for a disposition parameter named twice.\n\nEach part's headers are now read once into PartHeaders, which refuses a\nsecond Content-Disposition or Content-Type and any disposition parameter\nnamed twice in any case, counted before values are decoded.",
          "timestamp": "2026-10-30T04:49:14+01:00",
          "tree_id": "69f1d5293af57097bcaad1f59cf879ba86297de4",
          "url": "https://github.com/romnn/progeny/commit/c6bce85bb37d0341d5fa766161a58aea3959d6a9"
        },
        "date": 1793332867557,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2700.78515625,
            "range": "± 1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1081.528645515442,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 232.9322910308838,
            "range": "± 0",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "e553f24cbf4c011167f10e2a8faa638718d07130",
          "message": "fix(corpus): fetch the documents whose sources went dark, and survive the next one (#122)\n\n* fix(corpus): fetch the documents whose pinned stainless urls went dark\n\nStainless closed its public spec bucket, so the pinned URLs of anthropic,\nfinch, increase, lithic, orb and runway answer 403 and the corpus job has\nfailed since. Each now comes from its vendor's official latest-tracking\nsource; Anthropic's is published only gzip-compressed, so a `.gz` source\nis decompressed on download.\n\nCI now falls back to its most recent cached corpus and refreshes every\ndocument over it, so a source that goes dark keeps its last good copy and\nsurfaces as a warning instead of failing every run. The snapshots are\nre-recorded against today's documents.\n\n* fix(corpus): replace scaleway's instance api with stackit's iaas api\n\nEvery scaleway.com schema endpoint now answers a bot challenge, and no\nofficial public copy of the Instance API remains. STACKIT's IaaS API keeps\nthe slot's role, an EU cloud's single-product compute API, and is\npublished under Apache-2.0 on a branch that tracks its latest version.\n\n* fix(corpus): replace a cached document only with one that reads as a description",
          "timestamp": "2026-10-30T15:30:09+01:00",
          "tree_id": "d06b3adb8ebba32cf000e560efdac3bd6b9b38d3",
          "url": "https://github.com/romnn/progeny/commit/e553f24cbf4c011167f10e2a8faa638718d07130"
        },
        "date": 1793371009477,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2700.061197280884,
            "range": "± 1.5",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1080.001301765442,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 232.7747392654419,
            "range": "± 0.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "75af81bda14dff9f7f5e892ff3a1135327f754e3",
          "message": "fix(server): refuse a single multipart member that arrives in two parts (#123)\n\n* fix(corpus): fetch the documents whose pinned stainless urls went dark\n\nStainless closed its public spec bucket, so the pinned URLs of anthropic,\nfinch, increase, lithic, orb and runway answer 403 and the corpus job has\nfailed since. Each now comes from its vendor's official latest-tracking\nsource; Anthropic's is published only gzip-compressed, so a `.gz` source\nis decompressed on download.\n\nCI now falls back to its most recent cached corpus and refreshes every\ndocument over it, so a source that goes dark keeps its last good copy and\nsurfaces as a warning instead of failing every run. The snapshots are\nre-recorded against today's documents.\n\n* fix(corpus): replace scaleway's instance api with stackit's iaas api\n\nEvery scaleway.com schema endpoint now answers a bot challenge, and no\nofficial public copy of the Instance API remains. STACKIT's IaaS API keeps\nthe slot's role, an EU cloud's single-product compute API, and is\npublished under Apache-2.0 on a branch that tracks its latest version.\n\n* fix(corpus): replace a cached document only with one that reads as a description\n\n* fix(server): refuse a single multipart member that arrives in two parts\n\nA member the spec table declares single that arrived twice was appended\nto the first part's value. When that value was itself a JSON array, the\nsecond part was folded into it: `[\"a\"]` then `[\"b\"]` read as\n`[\"a\", [\"b\"]]`, a shape nobody sent. Such a body is now refused with\n`ParseError::RepeatedMember`; undescribed and repeated members still\ncollect their parts.",
          "timestamp": "2026-10-30T17:08:01+01:00",
          "tree_id": "a40d6d2ea56d231dbe7173a0be60feccd10b9e0c",
          "url": "https://github.com/romnn/progeny/commit/75af81bda14dff9f7f5e892ff3a1135327f754e3"
        },
        "date": 1793376913615,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2700.123697280884,
            "range": "± 0.8",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1079.653645515442,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 232.8359375,
            "range": "± 0",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "c969603ebb84b1498ec0a4fae083f078d052ab20",
          "message": "fix(server): read text by a plan per position instead of a list of string names (#125)\n\n* fix(corpus): fetch the documents whose pinned stainless urls went dark\n\nStainless closed its public spec bucket, so the pinned URLs of anthropic,\nfinch, increase, lithic, orb and runway answer 403 and the corpus job has\nfailed since. Each now comes from its vendor's official latest-tracking\nsource; Anthropic's is published only gzip-compressed, so a `.gz` source\nis decompressed on download.\n\nCI now falls back to its most recent cached corpus and refreshes every\ndocument over it, so a source that goes dark keeps its last good copy and\nsurfaces as a warning instead of failing every run. The snapshots are\nre-recorded against today's documents.\n\n* fix(corpus): replace scaleway's instance api with stackit's iaas api\n\nEvery scaleway.com schema endpoint now answers a bot challenge, and no\nofficial public copy of the Instance API remains. STACKIT's IaaS API keeps\nthe slot's role, an EU cloud's single-product compute API, and is\npublished under Apache-2.0 on a branch that tracks its latest version.\n\n* fix(corpus): replace a cached document only with one that reads as a description\n\n* fix(server): refuse a single multipart member that arrives in two parts\n\nA member the spec table declares single that arrived twice was appended\nto the first part's value. When that value was itself a JSON array, the\nsecond part was folded into it: `[\"a\"]` then `[\"b\"]` read as\n`[\"a\", [\"b\"]]`, a shape nobody sent. Such a body is now refused with\n`ParseError::RepeatedMember`; undescribed and repeated members still\ncollect their parts.\n\n* fix(server): read text by a plan per position instead of a list of string names\n\nThe generated server read a parameter or a form or multipart body by\ntrying it as-is and then re-reading every member not named in a flat\nlist of top-level string members. Members captured by\n`additionalProperties` and the members of a flat form-encoded object\ncould never be named there, so a captured string spelling a boolean or\na nested string member spelling a number was re-read and the request\nrefused.\n\nEach position now carries a reading plan decided from its type and from\nhow the client writes it: `Keep`, `Spelled`, `Items`, `Tuple`, `Object`\nwith a row per member and one for captured members, and `Whole` for a\nmultipart compound that arrives as one JSON part or as repeated parts.\nThe server reads the text by the plan in one pass, so a leaf's reading\nnever depends on its siblings, and a rejection carries the error for\nthe value as read. The flat string lists and `multipart::typed_members`\nare gone.",
          "timestamp": "2026-10-31T13:29:48+01:00",
          "tree_id": "55ad8961d26f83b2940f98bd71cd9b7e85043215",
          "url": "https://github.com/romnn/progeny/commit/c969603ebb84b1498ec0a4fae083f078d052ab20"
        },
        "date": 1793450182171,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2701.26953125,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1080.364583015442,
            "range": "± 0.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 233.1236972808838,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "a46923221375b86d128694de0f91ab3f8d61af7f",
          "message": "fix(generate): degrade nonproductive type cycles and let every walker terminate (#128)\n\n* fix(corpus): fetch the documents whose pinned stainless urls went dark\n\nStainless closed its public spec bucket, so the pinned URLs of anthropic,\nfinch, increase, lithic, orb and runway answer 403 and the corpus job has\nfailed since. Each now comes from its vendor's official latest-tracking\nsource; Anthropic's is published only gzip-compressed, so a `.gz` source\nis decompressed on download.\n\nCI now falls back to its most recent cached corpus and refreshes every\ndocument over it, so a source that goes dark keeps its last good copy and\nsurfaces as a warning instead of failing every run. The snapshots are\nre-recorded against today's documents.\n\n* fix(corpus): replace scaleway's instance api with stackit's iaas api\n\nEvery scaleway.com schema endpoint now answers a bot challenge, and no\nofficial public copy of the Instance API remains. STACKIT's IaaS API keeps\nthe slot's role, an EU cloud's single-product compute API, and is\npublished under Apache-2.0 on a branch that tracks its latest version.\n\n* fix(corpus): replace a cached document only with one that reads as a description\n\n* fix(server): refuse a single multipart member that arrives in two parts\n\nA member the spec table declares single that arrived twice was appended\nto the first part's value. When that value was itself a JSON array, the\nsecond part was folded into it: `[\"a\"]` then `[\"b\"]` read as\n`[\"a\", [\"b\"]]`, a shape nobody sent. Such a body is now refused with\n`ParseError::RepeatedMember`; undescribed and repeated members still\ncollect their parts.\n\n* fix(server): read text by a plan per position instead of a list of string names\n\nThe generated server read a parameter or a form or multipart body by\ntrying it as-is and then re-reading every member not named in a flat\nlist of top-level string members. Members captured by\n`additionalProperties` and the members of a flat form-encoded object\ncould never be named there, so a captured string spelling a boolean or\na nested string member spelling a number was re-read and the request\nrefused.\n\nEach position now carries a reading plan decided from its type and from\nhow the client writes it: `Keep`, `Spelled`, `Items`, `Tuple`, `Object`\nwith a row per member and one for captured members, and `Whole` for a\nmultipart compound that arrives as one JSON part or as repeated parts.\nThe server reads the text by the plan in one pass, so a leaf's reading\nnever depends on its siblings, and a rejection carries the error for\nthe value as read. The flat string lists and `multipart::typed_members`\nare gone.\n\n* fix(generate): degrade nonproductive type cycles and let every walker terminate\n\nTwo schemas naming only each other through single-branch unions lowered\nto newtypes of one another, an uninhabited cycle, and every walker that\nsees through aliases, newtypes and wrappers followed it forever: as a\nparameter it overflowed the generator's stack.\n\nFinalization now finds cycles made only of aliases and newtypes through\nboxes, before recursive aliases are promoted and boxed, and types their\nmembers as `serde_json::Value` with a new `nonproductive-cycle`\ndiagnostic. Cycles through a `null`, a list or a struct have finite\nvalues and stay typed, so the walkers that follow such edges (parameter\nshapes, multipart parts, default and example fitting, payload pruning,\ndiscriminator tags) now record the types they have followed and stop on\na revisit.",
          "timestamp": "2026-10-31T14:43:30+01:00",
          "tree_id": "d2ca8a5acd35de0d19d31d2a600cb928150eedc0",
          "url": "https://github.com/romnn/progeny/commit/a46923221375b86d128694de0f91ab3f8d61af7f"
        },
        "date": 1793454542879,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2700.90625,
            "range": "± 1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1080.7291660308838,
            "range": "± 1.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 233.15234375,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "e78e49d9b5aa4bf15346a280476bd228ecf19717",
          "message": "fix(generate): type non-consuming cycles by their finite values instead of recursing (#129)\n\nA type that reaches itself through wrappers and untagged branches without consuming input\nmade the generated decoders recurse on one value until the stack overflowed. Cycle\nnormalization now types a null-only wrapper cycle as `()` and a cycle through a union as\n`serde_json::Value`, reported as `non-consuming-cycle`, and a nullable member keeps an\n`Option` whenever its final type no longer spells one.",
          "timestamp": "2026-10-31T22:48:30+01:00",
          "tree_id": "55faa54f345e1f05ecd9e0df4ea98ecdd05b5ca4",
          "url": "https://github.com/romnn/progeny/commit/e78e49d9b5aa4bf15346a280476bd228ecf19717"
        },
        "date": 1793483722277,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2701.033853530884,
            "range": "± 1.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1080.473958015442,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 233.05859375,
            "range": "± 0",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "6df382bfc4884456c64e5bed03f4dec1ff10fc52",
          "message": "fix(generate): type an allOf/oneOf inheritance family as a union of its subtypes (#131)\n\n* fix(generate): type non-consuming cycles by their finite values instead of recursing\n\nA type that reaches itself through wrappers and untagged branches without consuming input\nmade the generated decoders recurse on one value until the stack overflowed. Cycle\nnormalization now types a null-only wrapper cycle as `()` and a cycle through a union as\n`serde_json::Value`, reported as `non-consuming-cycle`, and a nullable member keeps an\n`Option` whenever its final type no longer spells one.\n\n* fix(generate): type an allOf/oneOf inheritance family as a union of its subtypes\n\nA base whose oneOf lists subtypes that allOf it back folded each subtype through the base's\nown union, so a single subtype lowered to an alias of itself and several became unions of\ntheir siblings. A subtype now inherits the base's members and constraints without its\ndispatch, a discriminated family becomes a tagged union even with one subtype, and each\nfamily is reported once as `inheritance-cycle`. Mixed, closed, nested and multi-parent\nfamilies keep the existing handling.",
          "timestamp": "2026-11-01T03:59:38+01:00",
          "tree_id": "ff1107f6441d20180f893d80e4f82a4b7db4c48f",
          "url": "https://github.com/romnn/progeny/commit/6df382bfc4884456c64e5bed03f4dec1ff10fc52"
        },
        "date": 1793502377538,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2699.591145515442,
            "range": "± 0.7",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1080.5221347808838,
            "range": "± 0.9",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 232.96875,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "fcbd76764202d5e017f953badc222dedc02ea1a3",
          "message": "fix(generate): route every discriminator mapping value to its variant (#132)\n\n* fix(generate): type non-consuming cycles by their finite values instead of recursing\n\nA type that reaches itself through wrappers and untagged branches without consuming input\nmade the generated decoders recurse on one value until the stack overflowed. Cycle\nnormalization now types a null-only wrapper cycle as `()` and a cycle through a union as\n`serde_json::Value`, reported as `non-consuming-cycle`, and a nullable member keeps an\n`Option` whenever its final type no longer spells one.\n\n* fix(generate): type an allOf/oneOf inheritance family as a union of its subtypes\n\nA base whose oneOf lists subtypes that allOf it back folded each subtype through the base's\nown union, so a single subtype lowered to an alias of itself and several became unions of\ntheir siblings. A subtype now inherits the base's members and constraints without its\ndispatch, a discriminated family becomes a tagged union even with one subtype, and each\nfamily is reported once as `inheritance-cycle`. Mixed, closed, nested and multi-parent\nfamilies keep the existing handling.\n\n* fix(generate): route every discriminator mapping value to its variant\n\nA mapping that named one schema under several values routed only the first of them to that\nvariant, so a payload tagged with another landed in the fallback. The first value is now the\ntag the variant writes and the rest are aliases it reads and writes back unchanged, and a\ncomponent name the mapping sends to another branch no longer also names its own.",
          "timestamp": "2026-11-01T11:21:20+01:00",
          "tree_id": "9773472ef1d2e9dacd77be95d732d4bfc434dc7f",
          "url": "https://github.com/romnn/progeny/commit/fcbd76764202d5e017f953badc222dedc02ea1a3"
        },
        "date": 1793528885750,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2701.546875,
            "range": "± 2.4",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1080.302083015442,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 233.0143222808838,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "romnn",
            "username": "romnn"
          },
          "committer": {
            "email": "roman.dahm@gmx.de",
            "name": "romnn",
            "username": "romnn"
          },
          "distinct": true,
          "id": "fcbd6764b6d4cba4802161914139842e8106f82d",
          "message": "Bump version: 0.0.3 → 0.0.4",
          "timestamp": "2026-11-01T11:25:51+01:00",
          "tree_id": "c08c043e5f949bedd27241bf413329c8c987f724",
          "url": "https://github.com/romnn/progeny/commit/fcbd6764b6d4cba4802161914139842e8106f82d"
        },
        "date": 1793529309027,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2704.110676765442,
            "range": "± 2.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1080.4765625,
            "range": "± 0.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 232.9010410308838,
            "range": "± 0",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "53057fba2b762a0680e9f5f74895fb158813b2fa",
          "message": "feat(generate)!: give operations a typed request context and declared response headers (#135)\n\nThe generated `Api` gains `type Context: FromRequestParts<Self>`, extracted\nbefore any generated decoding and passed to every operation and to\n`on_rejection`, which now returns a full response. Server response variants\ncarry typed `{Op}{Arm}Headers` groups with a `raw` override, attached only once\nthe body encodes. The client reads the declared headers into arm payloads,\nleniently with degradations or strictly with `Error::HeaderDecode`.\n\nA `default` arm now refuses a status that an exact or range arm claims.\n\nCloses #133\nCloses #134",
          "timestamp": "2026-11-03T06:58:39+01:00",
          "tree_id": "306f9cfabcacd2b2d5d3106ac1a6a8418ff3c22b",
          "url": "https://github.com/romnn/progeny/commit/53057fba2b762a0680e9f5f74895fb158813b2fa"
        },
        "date": 1793685863908,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2811.923176765442,
            "range": "± 1.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1131.4296875,
            "range": "± 0.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 236.4244785308838,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "romnn",
            "username": "romnn"
          },
          "committer": {
            "email": "roman.dahm@gmx.de",
            "name": "romnn",
            "username": "romnn"
          },
          "distinct": true,
          "id": "7385732cc3284bd0da39cb9a9ac5012d42276530",
          "message": "Bump version: 0.0.4 → 0.0.5",
          "timestamp": "2026-11-03T06:59:41+01:00",
          "tree_id": "04f6ce27b0526f68cf652e17a46889ef92daafa4",
          "url": "https://github.com/romnn/progeny/commit/7385732cc3284bd0da39cb9a9ac5012d42276530"
        },
        "date": 1793686265363,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2809.127603530884,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1130.8424472808838,
            "range": "± 0.7",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 236.40625,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "92e7698ca9db938aa449cefab9f05e094882aced",
          "message": "fix(generate): keep operation types clear of the client and server module names (#137)\n\nAn operation's types are named after its stem, and nothing checked them\nagainst the support types the generated client and server re-export, so\nan operation `decode` with several failure arms defined a second\n`DecodeError`, and `rejection` a second `RejectionResponse`, and the crate\ndid not compile. Such an operation now takes the next suffix, as one\ncolliding with another operation already does, and the arm header types\nstay clear of the same names.\n\nCloses #136",
          "timestamp": "2026-11-03T16:19:06+01:00",
          "tree_id": "ef0bdd3fb13ab4c03b1d7c999e5dac3f57bc2f3e",
          "url": "https://github.com/romnn/progeny/commit/92e7698ca9db938aa449cefab9f05e094882aced"
        },
        "date": 1793719587054,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2810.17578125,
            "range": "± 1.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1130.489583015442,
            "range": "± 0.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 236.3255205154419,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "d85010740c258193ed244989adc9ce9e40fb04f3",
          "message": "ci: sync the snapshot profile, mise retries and lint gate (#139)",
          "timestamp": "2026-11-08T17:05:05+01:00",
          "tree_id": "b38e9401334115a5dcb946c6e04da9c1c20698b9",
          "url": "https://github.com/romnn/progeny/commit/d85010740c258193ed244989adc9ce9e40fb04f3"
        },
        "date": 1794154216405,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2810.649739265442,
            "range": "± 1.6",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1132.0455722808838,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 236.4505205154419,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.99.1 (58cf8f9c3 2026-10-13)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "4f4188e6a3e07f0f532c22a26e322502421a3acd",
          "message": "fix(generate): send a multipart union of strings as a text part (#142)\n\n* fix(generate): send a multipart union of strings as a text part\n\nA multipart member typed as a union whose every branch is a string was\nwritten as a JSON part, so it arrived quoted. It is now a text part, as a\nstring or a string enum is, and the server keeps its text instead of\nreading the JSON it might spell, so a string such as `123` stays a string.\nA union that may hold a number, an object, a list or raw bytes stays one\nJSON part, and so does any member whose encoding declares a JSON content\ntype.\n\nCloses #138\n\n* fix(cli): drop the must_use that ExitCode already carries\n\n* fix(generate): decide a multipart part's kind and text in one walk\n\n* fix(generate): ignore a styled part's content type as OpenAPI does\n\n* fix(generate): keep every other part's content type as it was",
          "timestamp": "2026-11-18T18:24:09+01:00",
          "tree_id": "b06ffe6a00173d6d3638679c947b2b2c5d7e5917",
          "url": "https://github.com/romnn/progeny/commit/4f4188e6a3e07f0f532c22a26e322502421a3acd"
        },
        "date": 1795023011511,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2903.3359375,
            "range": "± 1.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1217.65625,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.0794267654419,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "12ac38ab184ea65abc4ad933b48d11518662b3db",
          "message": "feat(generate): build a server error reply from its status (#143)\n\n* fix(cli): drop the must_use that ExitCode already carries\n\n* feat(generate): build a server error reply from its status\n\nA server response enum whose operation declares `default`, and whose\n`4XX` and `5XX` exact and range arms and `default` all carry one body\ntype, implements the new `server::ErrorResponse<B>`. Its\n`error(status, raw_headers, body)` builds the arm a client reads the\nstatus by: the exact arm, then the range arm of the status's class, then\n`default`, so `default` never takes a status another error arm claims.\nAn arm with typed headers gets them unset and the raw headers as `raw`.\n\n`ErrorResponse` joins the names an operation's types stay clear of.\n\nCloses #140\n\n* fix(generate): pick an error arm among the arms a client decodes by",
          "timestamp": "2026-11-18T21:19:58+01:00",
          "tree_id": "d9108e5c1747407054da414ec1b8bdc5ecc0ed06",
          "url": "https://github.com/romnn/progeny/commit/12ac38ab184ea65abc4ad933b48d11518662b3db"
        },
        "date": 1795033539002,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2815.649739265442,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1130.079426765442,
            "range": "± 0.7",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 235.5169267654419,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "1b7dde4cb741995c5e4e26159b84c2df80aa38b1",
          "message": "feat(generate)!: stream binary server responses (#144)\n\n* fix(cli): drop the must_use that ExitCode already carries\n\n* feat(generate): build a server error reply from its status\n\nA server response enum whose operation declares `default`, and whose\n`4XX` and `5XX` exact and range arms and `default` all carry one body\ntype, implements the new `server::ErrorResponse<B>`. Its\n`error(status, raw_headers, body)` builds the arm a client reads the\nstatus by: the exact arm, then the range arm of the status's class, then\n`default`, so `default` never takes a status another error arm claims.\nAn arm with typed headers gets them unset and the raw headers as `raw`.\n\n`ErrorResponse` joins the names an operation's types stay clear of.\n\nCloses #140\n\n* fix(generate): pick an error arm among the arms a client decodes by\n\n* feat(generate)!: stream binary server responses\n\nA binary server response arm now carries `Box<axum::body::Body>` instead\nof a buffered `Vec<u8>` or `Bytes`, and `support::respond_bytes` passes\nit through, so a handler can stream a stored file without holding it\nwhole. Bytes already in memory convert with `.into()` into one frame\nwhose exact length is sent as `Content-Length`. A stream that fails after\nthe head is sent ends the response early, which the client reads as a\nbody that broke off.\n\nA response enum with a binary arm derives only `Debug`, since a stream\ncannot be cloned. `formats.bytes` no longer affects server responses; it\nstill types raw request bodies and the bodies the client reads.\n\nCloses #141\n\n* fix(generate): make the stream abort test fail past the head, and say when a client sees it\n\n* docs(generate): say which write failures answer 500\n\n* style(generate): format the multipart, error constructor and streaming changes",
          "timestamp": "2026-11-18T22:41:50+01:00",
          "tree_id": "28620bfe5698e7e90f7a21c735e366842652fd30",
          "url": "https://github.com/romnn/progeny/commit/1b7dde4cb741995c5e4e26159b84c2df80aa38b1"
        },
        "date": 1795038543233,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2813.64453125,
            "range": "± 1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1127.704426765442,
            "range": "± 0.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 235.359375,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "316948e4b251841f344b332f242d324b69eec249",
          "message": "ci(lint): check formatting in CI (#149)\n\n* ci(lint): check formatting in a job of its own\n\n`task format:check` runs `task format` with `--check`, and `task format`\nnow also reaches the fuzz workspace and the differential harness, which\n`cargo fmt --all` from the root does not. The harness was unformatted, so\nthis formats it.\n\nCloses #148\n\n* fix(ci): pass cargo's format arguments to the workspace alone\n\n`task format -- -p progeny` handed `-p` to the fuzz workspace too, which\nhas no such package. Arguments now reach `cargo fmt --all` alone, and a\n`--check` among them is also passed to the fuzz and harness commands, so a\ncheck never rewrites a file.",
          "timestamp": "2026-11-19T23:00:36+01:00",
          "tree_id": "9f98793a7a5d3e4709a6fbc201ba226bba8999c7",
          "url": "https://github.com/romnn/progeny/commit/316948e4b251841f344b332f242d324b69eec249"
        },
        "date": 1795126037164,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2901.51171875,
            "range": "± 0.7",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1217.009114265442,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.0807285308838,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "90980b3ae7d86799581a3312b387ba3f26314dc0",
          "message": "fix(generate): give a repeated status one arm (#150)\n\n* fix(generate): give a repeated status one arm\n\n`4XX` and `4xx`, or `404` and `0404`, parse to one status pattern, and\neach became an arm: the client's status match got an unreachable second\narm, which fails a consumer that denies warnings, and the server got a\nvariant no client could receive. The model now keeps the arm of the key\nthat sorts first and reports the other as `repeated-status`, so every\nrenderer sees one arm per pattern.\n\nCloses #146\n\n* fix(generate): name the generated arm when a pick lands on a repeated status\n\nA media type picked at a response dropped for repeating another's status\ncannot be honoured, and generation stops before any diagnostic is shown,\nso the rejection now names the key whose arm is generated rather than\nclaiming the position declares no content.",
          "timestamp": "2026-11-20T00:55:22+01:00",
          "tree_id": "0b5585174ad06908069eba8165806811f3dec4d4",
          "url": "https://github.com/romnn/progeny/commit/90980b3ae7d86799581a3312b387ba3f26314dc0"
        },
        "date": 1795132867922,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2902.41015625,
            "range": "± 0.8",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1216.9869785308838,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.2708330154419,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "121c2dd04be42a36a8005fe543d03f3c53849d5a",
          "message": "fix(generate): send a string as JSON where its multipart encoding says so (#151)\n\n* fix(generate): send a string as JSON where its multipart encoding says so\n\nA multipart member that is a string on the wire, whose encoding declares\na JSON content type, was sent as bare text under that JSON header, so a\nserver honouring the header could not decode it. A plain string, a string\nformat, a string enum and a list of any of them are now written as their\nJSON, as a union of strings already was, and the server parses them back.\nThe rule applies where each string is met, so a list keeps one part per\nelement. An explicit `style`, `explode` or `allowReserved` makes OpenAPI\nignore the content type, so such a member stays a text part.\n\nCloses #145\n\n* fix(generate): keep a declared JSON content type governing, and base64 bare\n\nA styled member's JSON content type no longer turns its strings back into\nbare text: that reversed what a styled union of strings already sent, and\nOpenAPI 3.0 ignores the style fields on multipart encodings altogether.\nBase64 text stays as it is, because it encodes the declared content\nrather than being it, and quoting it corrupts that content.",
          "timestamp": "2026-11-20T02:06:53+01:00",
          "tree_id": "9e4b1ff72d6539babdb939021879de46e512d997",
          "url": "https://github.com/romnn/progeny/commit/121c2dd04be42a36a8005fe543d03f3c53849d5a"
        },
        "date": 1795137134456,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2901.811197280884,
            "range": "± 1.5",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1216.96875,
            "range": "± 0.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.3307285308838,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "5065147576753cc3103ef0af2019588376a226a4",
          "message": "fix(generate): allow type_complexity in every module that spells schema types (#153)\n\n* fix(generate): allow type_complexity in every module that spells schema types\n\nA per-field `#[expect(clippy::type_complexity)]` relied on a copy of\nClippy's scoring, and reached only struct fields. Cloudflare republished\nits description with a union variant whose payload is\n`Box<Option<Vec<Option<BTreeMap<String, Value>>>>>`, which no expectation\ncovered, so the generated types failed `cargo clippy -D warnings`.\n\nWhether the lint fires depends on the consumer's threshold and on Clippy's\nscoring, neither of which the generator sees, and an expectation that does\nnot fire is itself a warning in the consumer's build. The types, client and\nserver modules now open with one inner `#![allow]` instead, and the score\ncopy is gone. AGENTS.md says which suppressions generated code expects and\nwhich it allows.\n\n* fix(generate): pin the nested payload and name only deprecated as expected",
          "timestamp": "2026-11-20T03:55:00+01:00",
          "tree_id": "81b6e5ddd2240f45bfcd71a69c897f4c37f60af1",
          "url": "https://github.com/romnn/progeny/commit/5065147576753cc3103ef0af2019588376a226a4"
        },
        "date": 1795143638008,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2903.18359375,
            "range": "± 0.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1216.7994785308838,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 323.87890625,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "c32f58c325bacbdf5269b1c526e8c53a6c30453c",
          "message": "fix(generate)!: box a server response's typed header group (#152)\n\nA server response variant held its typed header group inline while its\nbody was boxed, so an arm typing many headers outgrew its siblings and\ntripped `clippy::large_enum_variant` in the generated server. The group is\nnow boxed as the body is, so a variant's size no longer depends on how\nmany headers an arm types.\n\nBREAKING CHANGE: a handler answers a typed header group as\n`headers: Box::new(FooOkHeaders { .. })`, or `group.into()`;\n`Default::default()` still works.\n\nCloses #147",
          "timestamp": "2026-11-20T05:01:33+01:00",
          "tree_id": "02a2ebdd99a11d80a735495117640375c6985b85",
          "url": "https://github.com/romnn/progeny/commit/c32f58c325bacbdf5269b1c526e8c53a6c30453c"
        },
        "date": 1795147624879,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2818.197916030884,
            "range": "± 1.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1129.09765625,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 235.6627597808838,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "b03af77d15d5023e70c4ae7855b1610a52f68b72",
          "message": "fix(generate): keep generated crates free of unfulfilled dead_code expectations (#157)\n\n* fix(generate): render no observer machinery for a strict client\n\nA strict client expected `dead_code` on its observer, on `notify` and on\n`observed`, which calls `notify`. Rust 1.88, the generated crate's declared\nminimum, treats an item expected dead as a root that keeps what it calls\nalive, so two of the three expectations went unfulfilled and failed a\nconsumer denying warnings; current stable passed.\n\nNothing a strict client decodes is ever degraded, so it now renders no\n`Observer`, no `observer` field and no `observed`, and `observe` keeps its\nsignature for parity while discarding the function. Nothing is dead, so\nnothing needs an expectation on any toolchain.\n\nCloses #154\n\n* fix(generate): allow dead_code once per support module\n\nThe generator tagged each support item it predicted a description would\nnot reach with its own `#[expect(dead_code)]`. That prediction was a hand\nkept copy of the runtime's call graph, and on Rust 1.88, the generated\ncrates' declared minimum, an item expected dead keeps what it calls alive:\na workspace for a single parameterless operation failed with 23\nunfulfilled expectations, and some predictions were wrong on stable too.\n\nWhich runtime items a description reaches, and whether the toolchain calls\nthe rest dead, are not the generator's to decide, so every generated\nsupport module now opens with one inner `#![allow(dead_code)]` and the\nper-item machinery is gone. Item dropping that keeps code out of the\noutput stays.\n\n* docs(generate): say a strict client drops its observer at once",
          "timestamp": "2026-11-20T16:23:25+01:00",
          "tree_id": "ecfdcc7586a3316da2f664337044b7481bc1a278",
          "url": "https://github.com/romnn/progeny/commit/b03af77d15d5023e70c4ae7855b1610a52f68b72"
        },
        "date": 1795188548989,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2817.734375,
            "range": "± 1.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1128.4609375,
            "range": "± 0.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 235.3528642654419,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "8f34d74dbd5d70888f57e5a04b4c3fcd4f63d9e2",
          "message": "fix(generate): allow dead_code in the deprecated-alias module (#158)\n\n* fix(generate): keep a deprecated type's alias live without the edges\n\nA crate's hidden aliases for deprecated types were crate-private, and an\nalias that only the client or the server names, such as a deprecated\nrequest body's, was dead code once `--no-default-features` compiled both\nedges out, failing a consumer denying warnings. The alias module is now\npublic in every packaging, as a workspace's already was, and a public item\nis never dead code.\n\nCloses #155\n\n* fix(generate): allow dead_code in the alias module instead of exporting it\n\nA public `__progeny_deprecated` module in every generated crate collides\nin a consumer that glob re-exports two of them, and a module packaging\nincluded into a private module could still leave an alias unused. Whether\nan alias is used is the consumer's build to decide, so the module stays\ncrate-private where it can and allows `dead_code` as an inner attribute,\nand each alias is hidden from the docs.",
          "timestamp": "2026-11-20T17:39:05+01:00",
          "tree_id": "ad1e31d9f7bd3b2e5c65310c040f922d88f29ec5",
          "url": "https://github.com/romnn/progeny/commit/8f34d74dbd5d70888f57e5a04b4c3fcd4f63d9e2"
        },
        "date": 1795193104666,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2817,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1128.852864265442,
            "range": "± 0.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 235.2825517654419,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "66aa96f2b1488fbfd6b2673dcc2f7f0f2e7ca83b",
          "message": "ci(corpus): lint generated crates under each feature selection and Rust release (#164)\n\nChecks crate-packaged generated crates with all features, none, and each edge alone, over two committed fixtures that reproduce #155 and #157, and lints them on Rust 1.88 and the four newest stable releases. Emitted workspaces use resolver 3.\n\nCloses #159\nCloses #160",
          "timestamp": "2026-11-21T00:48:41+01:00",
          "tree_id": "56c53756fbe2368dbad254c2b5edee4ad1ceb8e4",
          "url": "https://github.com/romnn/progeny/commit/66aa96f2b1488fbfd6b2673dcc2f7f0f2e7ca83b"
        },
        "date": 1795218852855,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2818.341145515442,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1128.419270515442,
            "range": "± 0.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 235.2239580154419,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "2031a5d2ff6094c6c58489a803e257efb4499df8",
          "message": "ci: sync with the house template and upgrade dependencies (#165)\n\nUpgrades Cargo and mise dependencies within the 14-day cooldown (cargo-fc 0.10, whose pedantic lint run also fails on Cargo's own warnings), adds the mise:upgrade task and a clean task that removes every build output, denies self-named module files, keeps cooldown out of the Hugo docs' go.mod, refreshes fuzz/Cargo.lock on every version bump, and bumps benchtrail to v0.5.1.",
          "timestamp": "2026-11-21T01:59:06+01:00",
          "tree_id": "a7b4883669a30c8ce337c78903911ece53a6cb11",
          "url": "https://github.com/romnn/progeny/commit/2031a5d2ff6094c6c58489a803e257efb4499df8"
        },
        "date": 1795223093764,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2817.205728530884,
            "range": "± 1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1128.6002597808838,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 235.5260410308838,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "bc482122f373eca31ceac5f69cf27df816d3af02",
          "message": "fix(generate): declare serde, serde_json, indoc and thiserror only where named (#163)\n\nEach generated manifest declares these four from a token scan of its own crate's rendered source, so Cargo's unused_dependencies lint stays quiet. A use behind a simple feature gate makes the dependency optional and joins it to that feature.\n\nCloses #156",
          "timestamp": "2026-11-21T05:12:26+01:00",
          "tree_id": "89fd0edfebf6d7011d27fe0f8db33f3980ef4dbb",
          "url": "https://github.com/romnn/progeny/commit/bc482122f373eca31ceac5f69cf27df816d3af02"
        },
        "date": 1795234764824,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2814.596353530884,
            "range": "± 0.9",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1127.071614265442,
            "range": "± 0.3",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 234.87890625,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "b83fa31e797bcdc9feed46079a44ca32badfa532",
          "message": "refactor(generate): drop repeated-status bookkeeping and duplicate tests (#166)\n\nDrops the repeated_positions bookkeeping, whose only effect was a reworded rejection that the general one now covers, and deletes four render tests that repeated checks other tests already make.",
          "timestamp": "2026-11-21T06:59:43+01:00",
          "tree_id": "257ecca0e7e4a6e5968773b167a7a1aa2d0508f0",
          "url": "https://github.com/romnn/progeny/commit/b83fa31e797bcdc9feed46079a44ca32badfa532"
        },
        "date": 1795241106707,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2817.4453125,
            "range": "± 0.9",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1127.91796875,
            "range": "± 0",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 234.8958330154419,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "a0135e084a313beca6939d46b8dd8f78ca0fffc1",
          "message": "fix(shape): flatten a union whose branch flattens its own union (#168)\n\nA branch that is itself members beside a union now counts as an object when it flattens by the same rules, and its nested union's members count as its own. Tag settlement demotes a tagged union to a JSON remainder when a union flattened below one of its variants, or a struct around it at the same object level, reads its tag first, so the struct keeps its typed fields.\n\nCloses #167",
          "timestamp": "2026-11-21T16:17:52+01:00",
          "tree_id": "971b8b33c6a7adbeaebc885e56b479c3c4129df9",
          "url": "https://github.com/romnn/progeny/commit/a0135e084a313beca6939d46b8dd8f78ca0fffc1"
        },
        "date": 1795274591590,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2817.26953125,
            "range": "± 1.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1128.1484375,
            "range": "± 0.9",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 234.9283847808838,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "481fb75bf804f63dccd69666a5c6c7d516a1b106",
          "message": "fix(generate): send an explicit null in a multipart JSON part (#171)\n\nA JSON part carries null as the JSON null, and a repeated JSON member keeps each null element in place; numbers and booleans whose encoding declares JSON become JSON parts. A text or file part, a null element of a repeated text or file member, and a null list as a whole stay omitted and are reported by the new multipart-null class.\n\nCloses #162",
          "timestamp": "2026-11-21T18:39:25+01:00",
          "tree_id": "69dcc4dc89d4624d00261dff46d52e892c59ecd2",
          "url": "https://github.com/romnn/progeny/commit/481fb75bf804f63dccd69666a5c6c7d516a1b106"
        },
        "date": 1795283099398,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2817.341145515442,
            "range": "± 1.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1128.1471347808838,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 234.9192705154419,
            "range": "± 0.2",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "ec9468fb50d030d1938d02555c5b189a03f37462",
          "message": "ci: split the conformance corpus job into three parallel parts (#174)\n\nThe corpus job ran its gates in turn for about 68 minutes while every other check took ten. A three-part matrix (hand-written, derive, strict) runs them side by side in about 27, 27 and 16 minutes, each step keeping its name behind an if.",
          "timestamp": "2026-11-21T20:17:15+01:00",
          "tree_id": "c98dcf0e86c010cf46342bda5bb6a9d84a2d408d",
          "url": "https://github.com/romnn/progeny/commit/ec9468fb50d030d1938d02555c5b189a03f37462"
        },
        "date": 1795289070554,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written peak rss",
            "value": 2815.565103530884,
            "range": "± 1.7",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1127.1640625,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 234.8229160308838,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "3 kept, 0 discarded, rustc 1.100.0 (0ef1bc386 2026-11-09)"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "31e955490cba421225e7c7a7e867930e7a0f0bca",
          "message": "ci(bench): profile each compile under valgrind and split CPU time by runner CPU (#172)\n\nbench-compile --valgrind profiles one compile of each crate after the timed repetitions: instructions from cachegrind, peak and average heap from massif, through a rustc wrapper that runs valgrind only on the primary package's library. History entries carry benchtrail's typed payload; CPU time records the runner's processor and the dashboard keeps one series per model. The bench workflow pins Rust and valgrind and no longer alerts across processors.\n\nCloses #169",
          "timestamp": "2026-11-22T13:37:18+01:00",
          "tree_id": "9094784e278b006e1984a9996a42db6af71761f2",
          "url": "https://github.com/romnn/progeny/commit/31e955490cba421225e7c7a7e867930e7a0f0bca"
        },
        "date": 1795353187731,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 121582008042,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 2935.242233276367,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1621.7310628890991,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 34.05805966666667,
            "range": "± 0.12",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8370C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 2904.302083015442,
            "range": "± 2.8",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42491603002,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1090.7519836425781,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 613.5851898193359,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 11.655046666666665,
            "range": "± 0.13",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8370C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1215.673176765442,
            "range": "± 0.3",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2620808296,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.06449890136719,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.39322090148926,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.8386946666666666,
            "range": "± 0.01",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8370C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 323.81640625,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "0977773ff5bd9be7ba7500bd1fcf7a75db5734d5",
          "message": "ci(corpus): pin GitHub-hosted documents and run only pinned ones on pull requests (#173)\n\nAn upstream republish of a live-fetched corpus document could turn main red without any change in progeny. Pull requests and main now run only documents whose bytes are fixed.\n\n- Each of the 39 raw.githubusercontent.com documents gets a rev in corpus/manifest.toml, the commit whose bytes match its snapshot's digest, and is downloaded from that commit.\n- --pinned runs only committed and pinned documents, each verified against its snapshot before the run. Live vendor documents run only in the nightly full corpus, with cache keys of their own.\n- The quick tier swaps posthog, orb and jellyfin for airflow, lithic and influxdb.\n- corpus/specs is marked -text, so the committed documents keep their digests on Windows.\n- The payload gate expects a response's undeclared members back only where its type has an undeclared capture; a type both directions share reports and drops them, which influxdb's links object showed.\n\nCloses #161",
          "timestamp": "2026-11-22T14:35:38+01:00",
          "tree_id": "7650ce08f51a763638c71643ee71816dc826698b",
          "url": "https://github.com/romnn/progeny/commit/0977773ff5bd9be7ba7500bd1fcf7a75db5734d5"
        },
        "date": 1795356295824,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 121569038582,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 2935.2416229248047,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1624.697021484375,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 26.305685,
            "range": "± 0.34",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 2903.859375,
            "range": "± 0.7",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42491506413,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1090.7254333496094,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 613.3050518035889,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 9.262871333333335,
            "range": "± 0.04",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1216.4986972808838,
            "range": "± 1",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2621058370,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.06442260742188,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.44247055053711,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.6683973333333334,
            "range": "± 0.01",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 323.4739580154419,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "c042aef08f59cc672deb076192d9fa034fe2f69e",
          "message": "fix(probe): drive arbitrary JSON in a parameter as a string, and clean up builds per document (#176)\n\nTwo of the nightly full-corpus job's failures:\n\n- **A false failure on cloudflare.** Its `feedback` query parameter is arbitrary JSON, and the probe drove `{\"probe\":true}` into it. A form-exploded query sends an object as its members alone, so nothing arrived under the parameter's name, and the schema never allowed an object there anyway. Style-encoded parameters of arbitrary JSON are now driven as a string. A parameter declared with JSON `content`, which does carry an object under its name, keeps the object. Typing the parameter as the number its schema describes is #175.\n- **Build leftovers.** Every document's probe build, cloudflare's about 2 GB, and every document's compile build stayed in the target directory the gates share. Both gates now remove a document's own packages, read from `cargo metadata`, once they are done with it. They use the toolchain that built them, and keep the shared dependencies.\n\nThe runner loss itself is an OOM: building cloudflare's probe library peaks at 13.7 GiB in one rustc (see #170). This PR does not fix that, so #170 stays open.\n\nValidation: `cargo nextest run -p progeny -p xtask --all-features`; new tests fail without each probe change; `task corpus` (80/80); a local `task probe -- cloudflare` passes every driven operation; a local compile of okta now leaves the shared target unchanged (it grew 1.2 GiB before).\n\nRefs #170",
          "timestamp": "2026-11-22T22:10:14+01:00",
          "tree_id": "9fb63126129c817208640015f8f96feb5cbdd54c",
          "url": "https://github.com/romnn/progeny/commit/c042aef08f59cc672deb076192d9fa034fe2f69e"
        },
        "date": 1795383857104,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 121619867061,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 2935.239959716797,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1624.3682327270508,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 31.619334,
            "range": "± 0.06",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8370C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 2904.440103530884,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42491687303,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1090.7519836425781,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 614.144889831543,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 11.00096,
            "range": "± 0.11",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8370C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1216.005208015442,
            "range": "± 0.8",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2620932990,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.06449890136719,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.39317035675049,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.813761,
            "range": "± 0.01",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8370C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 323.2981767654419,
            "range": "± 0",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "ff30df87d3fa434c67cd700653924390b61bf45a",
          "message": "fix(shape): read a numeric enum split across a union's branches as that enum (#177)\n\nA numeric enum written as one constant per branch, such as cloudflare's `feedback` parameter or discord's titled-`const` enums, degraded to arbitrary JSON as a wild union: every branch was the same scalar, so the first read every number.\n\nThe merged view now reads such a union as the single schema that says the same, `{type: <kind>, enum: <admitted values>}`, so the classifier, a `format` beside the union and enclosing unions all read one list. Values go through the existing list-beside-a-union narrowing, so `oneOf` refuses a value two branches list. Only a union written in exactly that way folds, checked by rebuilding each schema from its permitted fields: the union with a `type`, a `format` and annotations, each branch a numeric `enum` or `const` with a `type` and annotations, or the `null` type. OpenAPI `x-` extensions count as annotations, and no other unknown keyword does. The branches must read as one scalar that agrees with the union's own `type`. That scalar must hold every value: integers within `i64`, and numbers whose literal every decoder reads as the same `f64`.\n\nCorpus: cloudflare's wild-union occurrences go from 35 to 6, and discord's `MessageType` record (63) is gone. #178 tracks integers refusing a payload written as `1.0`, which this extends to the folded unions.\n\nValidation: `cargo nextest run -p progeny -p xtask --all-features`, with a test that fails when any eligibility rule is removed; `task corpus` (80/80 after re-recording cloudflare and discord); `cargo lint`.\n\nCloses #175",
          "timestamp": "2026-11-22T23:51:26+01:00",
          "tree_id": "d44cbc15fe5031d87ca681593230a9af356aecbd",
          "url": "https://github.com/romnn/progeny/commit/ff30df87d3fa434c67cd700653924390b61bf45a"
        },
        "date": 1795389638072,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 121566480017,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 2935.255355834961,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1623.5970315933228,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 25.524603666666668,
            "range": "± 0.11",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 2905.477864265442,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42492079155,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1090.7282104492188,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 613.3064937591553,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 8.948200666666667,
            "range": "± 0.06",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1216.973958015442,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2621152277,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.06442260742188,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.40217590332031,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.6557223333333333,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 323.8294267654419,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "d59887ee3cdf3cab924f8c0a04bb7147c1d4566e",
          "message": "fix(probe): probe each document through workspace packaging (#180)\n\nThe nightly runner was lost every night building cloudflare's probe: as one crate, its library takes 13.7 GiB of rustc on a 16 GiB hosted runner. The probe now generates each document through workspace packaging, so the types, client and server compile as crates of their own, and the workspace root becomes the package that holds the probe test. For cloudflare the largest rustc is now the probe test at 10.6 GiB; the generated libraries peak at 6.2, 5.3 and 5.1 GB.\n\nA nightly run dispatched on this branch built and passed cloudflare, okta, lithic, influxdb and oxide on the hosted runner. Its one failure, airflow's `warning_type` parameter, was the probe driving an object into nullable arbitrary JSON, now driven as a string like the non-nullable case; `task probe` passes the whole quick tier locally.\n\nCloses #170",
          "timestamp": "2026-11-23T01:52:18+01:00",
          "tree_id": "8bf936facd74e6bef5c56911f11cc2069e597906",
          "url": "https://github.com/romnn/progeny/commit/d59887ee3cdf3cab924f8c0a04bb7147c1d4566e"
        },
        "date": 1795397427599,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 121618792664,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 2935.242233276367,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1621.7311000823975,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 32.96390666666667,
            "range": "± 0.05",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8573C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 2903.3828125,
            "range": "± 0.9",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42492127124,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1090.7519836425781,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 614.144889831543,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 11.616962333333333,
            "range": "± 0.01",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8573C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1215.6171875,
            "range": "± 1",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2620846544,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.06449890136719,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.393221855163574,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.849977,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8573C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.2122392654419,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "8f112f1a5f0919b8250944ef652b4ef57bc7cbd0",
          "message": "docs(generated-code): say that a generated integer reads only 1, not 1.0 (#181)\n\nJSON Schema counts `1.0` and `1e0` as integers, but a generated Rust integer reads only `1`. #178 asked whether generated integers should accept the other spellings. They won't:\n\n- No example on a `type: integer` schema in the pinned corpus documents uses a decimal point or an exponent.\n- Accepting them on every decode path would add a cost to every integer field.\n- Accepting them only on the lenient read path would let an untagged union pick an integer branch the strict decoder refuses.\n\nThe generated-code docs now give producers the rule (send `1`) and say what a consumer sees for `1.0`: `None` with a reported degradation in a lenient response, an error in strict decoding, and a rejected request on a generated server.\n\nCloses #178",
          "timestamp": "2026-11-23T02:41:15+01:00",
          "tree_id": "bb4f55eb374680e62a7603ce44e874bc49ff0667",
          "url": "https://github.com/romnn/progeny/commit/8f112f1a5f0919b8250944ef652b4ef57bc7cbd0"
        },
        "date": 1795399822034,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 121562878187,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 2935.2368774414062,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1634.0800371170044,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 26.299666000000002,
            "range": "± 0.14",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 2903.25390625,
            "range": "± 1.8",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42492259560,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1090.7388153076172,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 612.6395139694214,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 9.164555666666667,
            "range": "± 0.03",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1216.5533847808838,
            "range": "± 0.8",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2621131823,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.06484985351562,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.649274826049805,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.6598926666666666,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 323.48828125,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "c38944bf4bf955215a0b1ea26ad1bcb20dd39a54",
          "message": "refactor(xtask): render emitted Rust with quote, not string templates (#182)\n\nxtask built the Rust it emits as text with `indoc::formatdoc!`, while the generator renders with `quote`. Text templates don't know Rust's syntax, and the probe's boundary had a real scope bug: the planner rendered a type for one module, flattened it to a `String`, and rewrote `super::types` textually for the test crate, so a path such as `super::support::Rfc3339<…>` could survive unresolvable.\n\n- **Probe.** The harness plan carries names as identifiers and the body type as tokens. The type renderer spells it in a new external scope rooted at the types crate, which the probe package depends on as `generated`. Driver values take their type from the params struct by inference, and the textual rewrite is gone.\n- **Payloads and the runtime benchmark.** The plan carries the type's name and whether it is a read form, and xtask builds the path with `quote!`.\n- **Example.** The fixed hand-written test is now a checked-in fixture, `corpus/example/both_halves.rs`, copied into the scratch crate.\n- **Differential.** The test crate's module declarations are quoted.\n- **Formatting.** One xtask function parses every emitted file as a `syn::File` and formats it with `prettyplease`, failing with the file and subject on a parse error.\n\nValidation: before and after every commit, `task probe -- petstore-31 airflow okta` (and petstore through derive, and `deprecated-request-body`), `task payloads` (1352 checked, 18 vendor defects tolerated, 218 not checkable), `task example` (37 passed), `task differential` (32 passed) and `task bench:runtime -- --generate-only petstore-31` gave identical results; `cargo nextest run -p progeny -p xtask --all-features` (966 pass); `cargo lint`.\n\nCloses #179",
          "timestamp": "2026-11-23T03:42:21+01:00",
          "tree_id": "6370099bc28ca0936f6c8988e976a546e72671d8",
          "url": "https://github.com/romnn/progeny/commit/c38944bf4bf955215a0b1ea26ad1bcb20dd39a54"
        },
        "date": 1795403500440,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 121567891277,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 2935.234649658203,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1635.8641271591187,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 31.92305566666667,
            "range": "± 0.34",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 2902.361978530884,
            "range": "± 0.7",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42489006697,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1090.732666015625,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 612.7728185653687,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 10.957057,
            "range": "± 0.08",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1215.3671875,
            "range": "± 0.2",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2621091847,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.0631103515625,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.41296863555908,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.8167393333333334,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 323.3802080154419,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "15924d0dae26eb92acbeb40bd4eb916c73431b8d",
          "message": "ci(lint): run the spellcheck as a step of the format job (#187)\n\nOn three `main` commits (`2031a5d`, `31e9554`, `0977773`) every workflow run succeeded, but the `spellcheck` check run stayed `in_progress` with a `success` conclusion and a completion time 7–9 seconds after it started, so the commit never reported green and waiting for CI timed out after three hours. It is always the spellcheck, the one job that finishes within seconds. The spellcheck is now a step of the `format` job, which installs `typos` alongside `task`, so no job that short remains. No branch protection or ruleset requires the old check name.\n\nValidation: actionlint.\n\nCloses #186",
          "timestamp": "2026-11-23T04:31:05+01:00",
          "tree_id": "e22cddba5977b094fa3e03d4cbbb280e8a133464",
          "url": "https://github.com/romnn/progeny/commit/15924d0dae26eb92acbeb40bd4eb916c73431b8d"
        },
        "date": 1795406796638,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 121599378318,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 2935.249069213867,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1632.029281616211,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 31.052055333333332,
            "range": "± 0.18",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8573C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 2903.65234375,
            "range": "± 1.3",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42490660743,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1090.732666015625,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 613.0465860366821,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 10.81593233333333,
            "range": "± 0.04",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8573C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1215.7734375,
            "range": "± 0.2",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2620942330,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.0631103515625,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.412967681884766,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.7984110000000001,
            "range": "± 0.01",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8573C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.1471347808838,
            "range": "± 0",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "5e354bcbc8a966e26163741cbdbcda532c894d2e",
          "message": "docs(corpus): record the survey of the wild unions left after the numeric fold (#192)\n\nThe survey #184 asked for: after #175, 893 wild-union occurrences remain in 88 records across 49 documents. `corpus/findings.md` gains a section with the reasons the classifier gives, the large and recurring shapes, and a verdict for each:\n\n- **Typable, filed.** `required`-only branches as a presence constraint (#188), a scalar beside const-tagged objects (#190), and a string enum beside a patterned string (#183, in #191).\n- **Kept as arbitrary JSON.** Disjoint optional-member objects (#189, `wontfix`): a struct would refuse payloads the schema accepts. Also overlapping objects, unions nested in unions, and `oneOf`s over `allOf` compositions.\n\nThe survey changes no generated code. The grouping script and its output are not committed.\n\nCloses #184",
          "timestamp": "2026-11-23T05:33:47+01:00",
          "tree_id": "e735a84d0e0d023fefe3b5ca620a6b597c876c9b",
          "url": "https://github.com/romnn/progeny/commit/5e354bcbc8a966e26163741cbdbcda532c894d2e"
        },
        "date": 1795410202369,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 121568270241,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 2935.2368774414062,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1634.079924583435,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 25.165879999999998,
            "range": "± 0.25",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 2904.704426765442,
            "range": "± 1",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42488022411,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1090.7388153076172,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 612.2996234893799,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 8.97375,
            "range": "± 0.04",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1216.868489265442,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2621083824,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.06484985351562,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.649274826049805,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.6629523333333333,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 323.6184892654419,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "0cb1daddf96e7b738d7ea55fedcd0c48c8853e0e",
          "message": "fix(shape): read a string enum beside restricted strings as one string (#191)\n\nA string enum beside a string branch degraded to arbitrary JSON as a wild union. airflow's `warning_type` (`anyOf` of the `DagWarningType` enum, a patterned string and `null`) generated `Option<serde_json::Value>`: progeny's generated string enums keep any other string, so the enum swallowed the later branch's strings.\n\nA string-only `anyOf` written in a closed grammar now reads as one string where today's ambiguity check fails. The grammar is checked on the written schemas with #177's projection: inline string `enum`/`const` branches, `$ref`s to such enums that add only annotations, `null`, and `type: string` branches with optional `pattern`, `minLength`, `maxLength` and a format that reads as a string.\n\n- With an unrestricted string branch, the union is one open string enum of every listed value in document order.\n- With only restricted string branches beside the enums, it is `String`, and the dropped restrictions are reported once at the union. A branch whose `format` still reads as plain text, such as `email`, counts as unrestricted.\n- `oneOf` keeps today's reading, because its exclusivity can remove listed values (vapi's `backgroundSound`). So do unions told apart today, and a lone named enum beside `null`, which keeps its alias.\n- An enclosing union compares the folded union by what generation emits. A folded `String` reads every string, so a later string branch makes the enclosing union ambiguous, while a later integer is still told apart.\n\nCorpus: the wild unions at airflow's `warning_type` (and its query parameter), runway's `ratio` and telnyx's `SpendGroupBy` become `String`, each now reported among the restrictions the type does not hold.\n\nValidation: `cargo nextest run -p progeny -p xtask --all-features` (971 pass), with tests that fail when any of the 11 rules is removed; `task corpus` (80/80 after re-recording airflow, runway and telnyx); `task probe -- airflow`; `cargo lint`.\n\nCloses #183",
          "timestamp": "2026-11-23T15:48:07+01:00",
          "tree_id": "b7149f046dcaa8e8209a20cc79abf49361aac12a",
          "url": "https://github.com/romnn/progeny/commit/0cb1daddf96e7b738d7ea55fedcd0c48c8853e0e"
        },
        "date": 1795447525460,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 121602822972,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 2935.2408905029297,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1626.5602912902832,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 31.919713333333338,
            "range": "± 0.33",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8573C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 2902.678384780884,
            "range": "± 1",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42489720653,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1090.7340240478516,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 609.127799987793,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 11.235305000000002,
            "range": "± 0.05",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8573C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1215.6744785308838,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2620916290,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.06289672851562,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.66946506500244,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.8231679999999999,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8573C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 323.65234375,
            "range": "± 0.3",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "5c497824b362f045e3e03938348cff9bd9f54c87",
          "message": "fix(shape): read a union of required lists as the struct it constrains (#193)\n\nAn object whose `anyOf` or `oneOf` branches only add `required` names to its own members is a presence constraint, not a union of types. twitter's `CreateUsersBookmarkRequest` (`properties: {folder_id, tweet_id, tweet_ids}`, `anyOf: [{required: [tweet_id]}, {required: [tweet_ids]}]`) said \"one of `tweet_id` or `tweet_ids`\" and degraded to arbitrary JSON as a wild union.\n\n`merge::view` now reads such a schema as its struct, with the members the rule names optional, and reports the dropped `anyOf`/`oneOf` as a restriction the type does not hold. Every consumer sees the same plain struct view. The grammar is closed and checked on the written schemas, using #177's projection:\n\n- **The object.** `type: object` (or `object | null` for an `anyOf`), its own `properties` and `required`, `additionalProperties`, a sibling `not`, and annotations.\n- **Each branch.** A non-empty `required` list of declared members, and annotations.\n\nAnything else keeps today's reading: a branch naming an undeclared member, branches with members of their own (flattened as before), a discriminator, `minProperties`, or an `anyOf` whose rule the object's own `required` already satisfies. An enclosing union treats the folded struct as overreaching, since it now reads `{}`, which the rule refused.\n\nCorpus: 45 wild unions in 10 documents become structs (38 `anyOf`, 7 `oneOf`; clerk, cloudflare, github-31, intercom, lithic, openai, resend, telnyx, twitter, urlbox). The newly typed members report their own restrictions. intercom's `POST /messages` examples are now checked against the typed body and contradict it (a string `from.id`, a `null` body), so they appear as vendor defects. `task payloads` checks 19 more github-31 request examples (1371 checked, from 1352), with vendor defects unchanged.\n\nKnown limitation: an enclosing union that relied on the rule to tell its branches apart can now degrade. In `anyOf: [A, B]`, `A` is a closed object with an optional `note`, and `B` requires `id` or `slug` through such a rule. Every valid `B` carries a member `A` refuses. As a struct, though, `B` also reads `{}`, so the comparison no longer proves `A` never takes a `B`, and the union becomes arbitrary JSON. That reading is safe, and no document in the corpus has the shape; no enclosing union degraded.\n\nValidation: `cargo nextest run -p progeny -p xtask --all-features` (975 pass), with tests that fail when any of the 15 rules is removed; `task corpus` (80/80 after re-recording the 10 documents); `task payloads`; `task probe -- petstore-31 okta`; `cargo lint`.\n\nCloses #188",
          "timestamp": "2026-11-23T17:15:30+01:00",
          "tree_id": "b30558cdace6d04a77802d6ebe01ea3d6681f210",
          "url": "https://github.com/romnn/progeny/commit/5c497824b362f045e3e03938348cff9bd9f54c87"
        },
        "date": 1795452612933,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 121582565222,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 2935.2454223632812,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1627.3993740081787,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 25.490065,
            "range": "± 0.39",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 2905.127603530884,
            "range": "± 0.3",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42489025735,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1090.7328643798828,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 610.5506610870361,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 8.989368666666666,
            "range": "± 0.06",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1216.6510410308838,
            "range": "± 0.3",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2620929968,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.06526184082031,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.73916053771973,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.6514036666666667,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.0924472808838,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "f90c94ea68dcb204d93a08dc4ddcd9ffe1e40e89",
          "message": "fix(shape): read a scalar beside tagged objects by kind, then by tag (#194)\n\nA union of a scalar beside objects that each name themselves in one member degraded to arbitrary JSON. vapi's `voicemailDetection` (the string `off` beside four objects, each requiring `provider` with a value of its own) reported that an object branch accepts a later one's payloads. Tag inference gave up as soon as one branch was not an object, though a tag only needs to tell apart branches that read the same JSON kind.\n\nSuch a union is now read by kind first and by tag second, but only after everything else has settled. That way typing it can never change another union's reading:\n\n- **Deferred.** Where the existing readings would report a wild union, a union whose non-object branches are told apart by the existing ordered comparison, and whose objects by the existing constant-tag inference, is recorded and stays opaque. Classification and tag settlement then run once, exactly as before. Settlement drops any candidate that one of its tag reads goes through.\n- **Admitted afterwards.** The admission check is read-only, and it is the same for every candidate whatever the order:\n  - Every object branch is a struct the settled graph already holds, unflattened, which lost no member to any union.\n  - Every other branch is scalar data: a scalar, a string enum, or a list of them. A fixed-position tuple is not admitted (#198).\n  - The union is not itself what a settled union reads its tag as.\n- **Installed, not re-settled.** An admitted union replaces only its fallback leaf (every `Option` around it is kept), and the scalar types it alone reaches are added. Diagnostics keep their discovery order. An admitted union drops exactly its own wild-union occurrence, and a rejected candidate's probes report nothing.\n- **Generated type.** An admitted union is generated with its tag carried: one variant per tagged object, one per other-kind branch, and the usual `Unknown` fallback. A non-object payload is tried against the other-kind variants, and an object is dispatched by its tag, in strict and lenient decoding alike.\n\nCorpus: 24 wild unions become typed: vapi 13 (`voicemailDetection`), openai 9 (tool-choice and prompt-variable unions, among them `ToolChoiceParam`, whose arms list several tag spellings), openrouter 1 (`McpToolCallError`) and opensearch 1 (`GeoShapes`, an array beside six tagged objects). openai's `AssistantsApiResponseFormatOption` stays arbitrary JSON, because its objects lose `type` to another union. In all four documents, the generated code of every union typed before is byte-identical.\n\nA new hermetic fixture, `scalar-beside-tagged-objects`, pins the carried-tag and array renderings in `task corpus:lint`. CI lints its generated crates on every Rust release from 1.88 to stable.\n\nTyping these unions can change downstream code the way any refinement of a `Value` does (#188 set that precedent). Generic defects that the review exposed are filed separately: #195, #196, #197, #198, #199, #200.\n\nValidation: `cargo nextest run -p progeny -p xtask --all-features` (1003 pass), with tests that fail when any admission rule, the deferral, or the installation boundary is broken; `task corpus` (81/81); `task payloads` (unchanged); `task differential`; `task corpus:lint` on 1.88 and stable; `cargo lint`.\n\nCloses #190",
          "timestamp": "2026-11-24T01:14:06+01:00",
          "tree_id": "e7e9d0d58d67a022db85f0a8f23a49e487e3b1dd",
          "url": "https://github.com/romnn/progeny/commit/f90c94ea68dcb204d93a08dc4ddcd9ffe1e40e89"
        },
        "date": 1795481054007,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 121584841496,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 2935.2277221679688,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1634.884687423706,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 24.91070433333333,
            "range": "± 0.15",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 2905.391926765442,
            "range": "± 1.2",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42489671596,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1090.7322235107422,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 610.5509538650513,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 8.355027333333334,
            "range": "± 0.08",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1216.970051765442,
            "range": "± 0.7",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2621145160,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.06526184082031,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.73916053771973,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.6085456666666667,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 323.66796875,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "d3fc178022b507a27e0f24f9193e92272289fecc",
          "message": "fix(xtask): retry a corpus download that failed in transit (#203)\n\nSeven pinned documents failed to download from `raw.githubusercontent.com` in one burst and failed `main`'s conformance job. A rerun passed. The log said only `GET <url>`.\n\n- **Retry.** A download is now one attempt of the request and its whole body, so a transfer cut off midway is retried too. It gets up to three attempts with a jittered exponential backoff of about 1–2 s and then 2–4 s, through `backon`'s blocking API. Retried failures are no response, a timeout, a 429, a 5xx, or a connection that dropped (reset, refused, unexpected EOF, including inside the gzip reader). A missing host, a body over the limit or any other status stays final at once. Each attempt has 55 s, so three still fit the former three-minute budget.\n- **Cause.** A failed fetch reports its cause chain (`{error:#}`), such as the status the server answered.\n- **Dependency.** `backon` 1.6.0 (with `fastrand` for the jitter) is in xtask only, with `default-features = false, features = [\"std\", \"std-blocking-sleep\"]`, and passes `cooldown.toml`.\n\nValidation: `cargo nextest run -p xtask` (the table-driven predicate test fails if the predicate never or always retries); a real download of a pinned document through the new path returns the same bytes; `cargo lint`, `task unused`, `task format:check`.\n\nCloses #201",
          "timestamp": "2026-11-24T04:28:27+01:00",
          "tree_id": "3fe7865144499ff8c128346e8b698222a5b1e490",
          "url": "https://github.com/romnn/progeny/commit/d3fc178022b507a27e0f24f9193e92272289fecc"
        },
        "date": 1795492722832,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 121567557802,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 2935.2408905029297,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1626.5602912902832,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 32.75279366666667,
            "range": "± 0.04",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 2904.26171875,
            "range": "± 0.3",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42488173711,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1090.7340240478516,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 609.4027137756348,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 11.525658333333334,
            "range": "± 0.02",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1215.770833015442,
            "range": "± 0.3",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2620846721,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.06289672851562,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.69637966156006,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.8658186666666667,
            "range": "± 0.01",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 323.92578125,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "b5314a27de37ba4c4a0ee89e2bf0155ca90e8de0",
          "message": "fix(contract): twin a struct whose read form gains a capture map (#202)\n\nA response type that gained a request use stopped capturing undeclared members. An optional-only struct reached only from responses had a lenient read form with an `extra` map. Reference the same type from a request, and it became one shared definition. Its `read::` path survived as a re-export, but `.extra` disappeared, undeclared response members were reported and then dropped, and `serde_json::from_value::<types::read::T>` turned strict. Any change that types a request body can cause this, such as #188 or #194.\n\nThe cause was a lossy sharing rule: `twin::differs` counted only required-member changes, while `loosen` also adds the capture map. One predicate now decides both. A struct whose read form gains a capture map gets its own read twin, and the existing fixed point splits the holders that name it. A struct whose own `additionalProperties` or flattened union already holds the leftovers stays shared. A tag-only branch payload that a lenient response reaches stays a struct, so its read form can capture. Request JSON, strict decoding output and configured capture maps are unchanged. A derive that `type-derives` names stays on the strict form. A read twin that cannot take it, such as `copy` beside the `extra` map, leaves it off with an `unsatisfiable-derive` warning instead of refusing the document. The report-and-drop paths that nothing reaches any more are deleted. The docs now define `Shared` by layout.\n\nCost, measured across the 81 documents: 2,364 more twin pairs (+3.0% contracts, +2.2% type-layer bytes; okta +12.8%, cloudflare +1.3%, nomad +29%). Peak rustc memory for `cargo check --lib -j1` rises 3.4% on okta (3.86 → 3.99 GiB) and about 0.5% on cloudflare (14.9 → 15.0 GiB). This was a shared machine, so CPU time is within noise.\n\nValidation: `cargo nextest run -p progeny -p xtask --all-features` (994 pass), with tests that fail without the capture seed or the payload protection; `task differential` (read types capture, round-trip extras and decode leniently on their own, under both serde strategies); `task corpus` (81/81, no snapshot change); `task payloads` (unchanged); `task corpus:compile`; `task corpus:lint` on 1.88 and stable; `cargo lint`.\n\nCloses #195",
          "timestamp": "2026-11-24T06:26:40+01:00",
          "tree_id": "d34a9b1752e4612a45f2dab1fd33915d5dca2c15",
          "url": "https://github.com/romnn/progeny/commit/b5314a27de37ba4c4a0ee89e2bf0155ca90e8de0"
        },
        "date": 1795500292344,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126999707668,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3189.696128845215,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1750.8578939437866,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 33.570782,
            "range": "± 0.12",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8573C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3051.83984375,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42473734119,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1090.5920486450195,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 610.7468185424805,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 11.250637333333335,
            "range": "± 0.05",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8573C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1217.19921875,
            "range": "± 0.3",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2615132197,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 92.9902114868164,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.4187650680542,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.823317,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8573C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 323.8072910308838,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "12a9899228055ea305760d52e65dba95b1846289",
          "message": "fix(contract): box enum payloads before the layout pass (#206)\n\nThe layout pass boxed a struct member on a recursive cycle even when the cycle already ran through a union, whose non-unit payloads the renderer boxes. telnyx's `ArithmeticExpression.left` was `Box<Expression>` although `Expression`'s arms already box. Some union arms even came out as `Box<Box<T>>` (qdrant's `Expression`).\n\nThe contract now owns payload storage. A pass before the layout pass wraps every non-unit payload of an untagged, tagged, carried-tag or keyed union, including #194's kind arms, in `TypeRef::Boxed`. The cycle breaker already treats that as indirect, so it no longer adds a second box. The renderer's separate boxing rule is deleted. Payloads render, decode and convert through the existing `Boxed` paths. A lenient probe decodes the inner type and boxes only the variant it keeps. JSON encoding, constructors, unit and fallback variants are unchanged.\n\nCorpus: 22 declarations in 5 documents lose a redundant `Box`:\n- telnyx's `ArithmeticExpression`/`ComparisonExpression` members;\n- qdrant's expression members and `Filter`/`Prefetch` fields, and its `Box<Box<…>>` arms;\n- posthog's `HogQlAutocomplete.source_query` and its `HogQlMetadata` arm;\n- opensearch's `bool_` and `inner_hits`;\n- logfire's `NotGroup` arms.\n\nIn 70 documents only decoder bodies change, with no change in behaviour. No snapshot changes.\n\nValidation: `cargo nextest run -p progeny -p xtask --all-features` (998 pass), with tests that fail when the pass, its placement or any union kind is removed; `task differential`, where a new `Chapter → Section → Passage` cycle only compiles with one box at the union arm and round-trips strictly, leniently and strict-to-read; `task corpus` (81/81); `task payloads`; `task example`; `task corpus:compile`; `task corpus:lint` on 1.88 and stable; clippy over the five changed documents' generated crates; `cargo lint`.\n\nCloses #197",
          "timestamp": "2026-11-24T19:16:04+01:00",
          "tree_id": "ba92a29dddac17c427b616f2f0b813fd16a6f2ed",
          "url": "https://github.com/romnn/progeny/commit/12a9899228055ea305760d52e65dba95b1846289"
        },
        "date": 1795546050699,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126953771704,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3192.639015197754,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1751.926601409912,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 27.617383666666665,
            "range": "± 0.08",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3049.247395515442,
            "range": "± 0.9",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42395053582,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1087.6321868896484,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 610.6283674240112,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 9.21675,
            "range": "± 0.13",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1216.8424472808838,
            "range": "± 0.2",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2615175517,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 92.98680877685547,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.41508674621582,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.6790543333333333,
            "range": "± 0.01",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 323.0924472808838,
            "range": "± 0",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "e349a9565e5b3ca62e5d9b48e12bbc4c796f76d4",
          "message": "fix(contract): give a shared multipart body a form of its own (#204)\n\nA schema used as a multipart request body and also anywhere in JSON lost its upload capability. Its binary file member was `Upload` (bytes, filename, content type) while only multipart saw it. One JSON use turned that field into `String` with an `encoding-collapse` diagnostic, so the multipart endpoint could no longer send arbitrary bytes or a filename.\n\nA shared multipart body now gets a form of its own at lowering: a copy named `<Name>Multipart`, whose own file members are `Upload`. A request in `multipart/form-data` selects it, for the client's method and the part table alike, and the server's handler reads it when multipart is the primary media type. JSON and URL-encoded uses keep the ordinary type and its `String`, because a `format: binary` in JSON has no byte encoding to go by. A body that nothing else sees is still retyped in place under its own name. The form is found through named aliases and nullable wrappers. It deduplicates only with another form of the same type, so it never takes over another struct's declaration. A derive that `type-derives` names stays on the form a request sends. The response type leaves it off with a warning, as #202 does for read twins, but only where a request actually sends that form. `encoding-collapse` is no longer emitted, and its spelling stays readable by diagnostic policies.\n\nCorpus: openai's `CreateContainerFileBody` (JSON plus multipart) and posthog's `DesktopFeedbackRequest` (URL-encoded plus multipart) lose their `encoding-collapse` records. Nothing else changes.\n\nThe source break is intended: the multipart method of such an operation now takes `<Name>Multipart`.\n\nValidation:\n- `cargo nextest run -p progeny -p xtask --all-features` (1002 pass), with tests that fail when any rule is removed.\n- `task example`: a new round trip sends non-UTF-8 bytes with a filename and content type through the multipart route, and a string through the JSON route.\n- `task corpus` (81/81), `task payloads`, `task differential`, `task corpus:compile`, `task corpus:lint` on 1.88 and stable, `cargo lint`.\n- `task probe -- posthog`.\n\nCloses #196",
          "timestamp": "2026-11-24T20:42:49+01:00",
          "tree_id": "a28c5eeb8ad60a2d18e51dce2e86b18a2ab9d50b",
          "url": "https://github.com/romnn/progeny/commit/e349a9565e5b3ca62e5d9b48e12bbc4c796f76d4"
        },
        "date": 1795551167543,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126983058950,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3192.677177429199,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1758.2401962280273,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 26.368596333333333,
            "range": "± 0.19",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3047.4609375,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42393896820,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1087.6087646484375,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 608.1092138290405,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 8.740624333333335,
            "range": "± 0.09",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1217.2721347808838,
            "range": "± 0.8",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2615268852,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 92.98688507080078,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.44698429107666,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.620766,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 323.65234375,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "6c79d009b8c68b195b0655fd97b981df74b27d99",
          "message": "refactor(contract): decide a read form of a named type in a function of its own (#207)\n\n#206 added a pass to `finalize::run` and #204 widened its read-form check. Each passed lint alone, but together they put the function one line over Clippy's `too_many_lines` limit, so `main`'s lint fails. The read-form check moves into `is_read_form`, a function of its own, with no change in behaviour.\n\nValidation: `cargo lint`, `cargo nextest run -p progeny`.",
          "timestamp": "2026-11-24T21:31:15+01:00",
          "tree_id": "5a598a290ab9b1d04ca61a5c6a770c5c76f14d87",
          "url": "https://github.com/romnn/progeny/commit/6c79d009b8c68b195b0655fd97b981df74b27d99"
        },
        "date": 1795554122934,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126950844705,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3192.66072845459,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1751.9144086837769,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 35.320426000000005,
            "range": "± 0.05",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3048.197916030884,
            "range": "± 2.1",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42410087918,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1087.6045379638672,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 610.965630531311,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 11.537687666666665,
            "range": "± 0.03",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1215.7421875,
            "range": "± 0.2",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2615267568,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 92.98628997802734,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.50859069824219,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.8822239999999999,
            "range": "± 0.01",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 323.5677080154419,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "fd091c1202c737c556bb1519f80461942e10d663",
          "message": "fix(shape): generate a tuple only at an arity Rust supports (#208)\n\nA closed `prefixItems` schema generated a tuple at any arity, which did not always compile or encode:\n- A one-element inline tuple was spelled `(T)`, which is just `T`.\n- A named one-element tuple struct used serde's newtype encoding and lost the array.\n- Rust implements `Debug` for tuples only up to 12 elements, and serde and progeny's lenient tuple support stop at 16.\n\nEach arity now gets a representation that holds:\n\n| Arity | Generated |\n|---|---|\n| 1 | `(T,)` inline. A named singleton is the newtype `Name(pub (T,))`, built as `Name((value,))`, so both encode `[value]`. |\n| 2–12 | the inline tuple or named tuple struct, as before |\n| 13–16 | always a named tuple struct, which derives field by field |\n| 17+ | `serde_json::Value`, with an `unsupported-construct` diagnostic naming the arity and the maximum of 16; union comparison treats it as arbitrary JSON too |\n\nNo corpus schema is affected: every positional schema in the corpus has two positions.\n\nValidation:\n- `cargo nextest run -p progeny -p xtask --all-features` (1007 pass).\n- `task differential`: named and inline tuples at 1, 12, 13, 16 and 17 round-trip strictly and leniently under both serde strategies. The singleton refuses a scalar and wrong lengths, and 17+ keeps any JSON unchanged. Removing any of the five rules breaks a test or the fixture's compile.\n- `task corpus` (81/81), `task payloads`, `task example`, `task corpus:compile`, `task corpus:lint` on 1.88 and stable, `cargo lint`.\n\nCloses #198",
          "timestamp": "2026-11-24T22:59:16+01:00",
          "tree_id": "1f1c823b67fc7b8755084383d20468f40a20726a",
          "url": "https://github.com/romnn/progeny/commit/fd091c1202c737c556bb1519f80461942e10d663"
        },
        "date": 1795559370962,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126945886500,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3192.6723709106445,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1758.2344398498535,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 26.27764833333333,
            "range": "± 0.17",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3047.6953125,
            "range": "± 0.7",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42400395387,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1087.6087646484375,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 608.1092138290405,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 8.693741333333334,
            "range": "± 0.05",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1216.66015625,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2615277072,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 92.98688507080078,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.44703674316406,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.6346383333333333,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 323.3958330154419,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "5fb401e1578a23c681dc17c85804b7aedfce0931",
          "message": "fix(xtask): compare payloads by exact value and by the type that holds a format (#209)\n\nThe payload gate (`task payloads`) could pass a type that changes a valid payload, and fail one that only respells it.\n\n- **Numbers (#199).** The gate compared numbers through `f64`, so `9007199254740993` and `9007199254740992.0` counted as equal. The detached test also parsed its expectation into a default `serde_json::Value`, which could drop digits. The test now reads the original JSON straight into the generated type, writes it back, and compares both sides as raw JSON. Equal number tokens pass. Otherwise both sides must normalize to the same exact decimal, so `1`/`1.0` and `1e2`/`100` pass, and a rounded value is a `PAYLOAD FAIL` with its path and both values. It uses the loader's own `Decimal`, moved to `load/decimal.rs`, with no tolerance and no second parser.\n- **Formats (#200).** A typed format normalizes its spelling: an expanded upper-case IPv6 address is written back compressed. The expectation walk now records each formatted leaf, including the scalar branch of a #194 union beside tagged objects. The gate compares a differing string at such a path through the field's own Rust type (`format_type`). A clock value must not lose a digit past the nanosecond, and a leap second passes only when the type writes it back as one. Plain strings still compare exactly.\n\nThe corpus counts are unchanged: 1371 round-tripped, 18 vendor defects, 199 not checkable.\n\nValidation:\n- `cargo nextest run -p progeny -p xtask --all-features` (1013 pass), with direct comparator tests for the number pairs, IPv6 respelling and the clock guard.\n- New detached fixtures: a large integer that passes through `int64` and fails through `number`; IPv6, UUID case, time offsets and a kept leap second through chrono and uuid; and the mixed union, which is checked to read the address into its typed branch. PR CI now runs them through `task test:integration` on the Linux leg.\n- `task payloads`, `task corpus` (81/81), `task differential`, `task unused`, `cargo lint`.\n\nCloses #199\nCloses #200",
          "timestamp": "2026-11-24T23:32:01+01:00",
          "tree_id": "a3671945e4b1d5084fed0223ccf9e2390ec672fc",
          "url": "https://github.com/romnn/progeny/commit/5fb401e1578a23c681dc17c85804b7aedfce0931"
        },
        "date": 1795561330922,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126965714811,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3192.66072845459,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1751.8448553085327,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 32.83992333333333,
            "range": "± 0.29",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3048.455728530884,
            "range": "± 1.1",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42400974941,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1087.619400024414,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 610.3880205154419,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 10.949829333333334,
            "range": "± 0.06",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1215.852864265442,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2615215767,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 92.98628997802734,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.569369316101074,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.8105323333333333,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 323.5846347808838,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "0bfb13159422f04a5b663636c92c87e2857de405",
          "message": "fix(api): serve operations a query in their path key tells apart (#210)\n\nSome descriptions write a query string into a path key, such as openai's `/responses?beta=true` beside `/responses`. The generated server registered one route per path and method, so a beta request reached the stable operation, and the reflection resolved it to the stable `Route` as well.\n\n- The path parser now splits the key's query off before parsing segments. The source key stays the operation's name, pointer and docs. The client appends the written pair ahead of the caller's query pairs.\n- The router classifier checks the path alone. Per path and method it admits one plain operation and one with a fixed `name=value` pair. Anything else, such as miro's bare `?`, a second pair, or a pair whose name the operation or its plain sibling also declares as a query parameter, is `unregistrable-route` at the original key and stays client-only.\n- The server registers one axum route per path and method. A query only tells apart two operations sharing a path and method, so a key whose path no plain key writes is registered and served exactly like a plain key at that path. Where a plain and a suffixed operation share a slot, the new `Route::from_matched_with_query` selects between them, comparing the pair percent-decoded, in any position. When the pair is absent or has another value, the plain operation serves the request, and a repeated selector key gets `404` without calling a handler. `Route::from_matched` returns `None` only where the query tells two routes apart. The probe records the request's query and resolves through the new lookup.\n\nCorpus snapshots change only in their refusals: anthropic loses its `router-refusal` of 106 operations, openai its refusal of `GET`/`DELETE /responses/{response_id}?beta=true`, and miro's `deleteGroup` omission now names the bare `?`.\n\nKnown limitation: a key that writes a variable into its query, such as `/search?q={term}` with `term` declared `in: path`, no longer fills that variable, because the query is split off before variables are bound. No corpus document writes one.\n\n## Validation\n\n- `task probe -- openai`: 374 driven with 5 beta failures before; 376 driven, all passing, after.\n- `task probe -- anthropic`: 256 driven with 167 failures before; 362 driven, all passing, after.\n- `task probe -- miro`: the same 19 failures before and after, from one vendor defect (a `204` declaring a body); `deleteGroup` stays omitted and `unGroup` is served.\n- `task example`, with a wire fixture for a capture before `?`, an ordinary pair and an `allowReserved` pair beside the selector, an encoded and a repeated selector key, a query-only `HEAD` and the miro shape.\n- `cargo nextest run -p progeny -p xtask --all-features`, `task corpus` (81/81), `task differential`, `task payloads` (unchanged), `task corpus:compile` strict and derive, `task lint:fc`, `cargo lint`, `task format:check`, `task unused`.\n\nCloses #205",
          "timestamp": "2026-11-25T04:59:54+01:00",
          "tree_id": "b8b6352bfc04bae06b3b511a999cc7a562bab036",
          "url": "https://github.com/romnn/progeny/commit/0bfb13159422f04a5b663636c92c87e2857de405"
        },
        "date": 1795581040927,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126959988810,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3189.2197341918945,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1760.829981803894,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 34.37909666666666,
            "range": "± 0.23",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3051.079426765442,
            "range": "± 2.1",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42418244156,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1088.0898513793945,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 610.858889579773,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 11.270278666666668,
            "range": "± 0.18",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1215.610676765442,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2634983806,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.4739990234375,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.93086338043213,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.8196883333333332,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.4283847808838,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "7bb7db4dacffef0369a9706a0a7d19b6ceb699cd",
          "message": "fix(client): lint the paginated example on every release and drop the guard's literal seed (#212)\n\nA paginated operation's generated client rendered its degraded-page guard as `if false || degradations.touches(…) || …`, which `clippy::nonminimal_bool` rejects on Rust 1.88, the oldest release generated manifests accept. The guard is now `[sites…].into_iter().any(|site| degradations.touches(site))`, with the same calls in the same order. No other renderer site seeds a condition with a literal.\n\nCI missed it because pagination is only ever configured, and the only crate that configures it, the example, was never linted on an older release. `task corpus:lint`, which each `generated crates on Rust …` job runs, now also lints the example crate on its toolchain through a new `example --lint <TOOLCHAIN>` mode that reuses the corpus gate's Clippy check. That adds a few seconds per job on a warm target.\n\n## Validation\n\n- `task corpus:lint TOOLCHAIN=1.88`: with the old guard the example fails with `nonminimal_bool`; with the new one it lints clean, and so does stable.\n- `task example` (41 wire tests, including the degraded-page refusal), `cargo nextest run -p progeny -p xtask --all-features`, `task corpus` (81/81, no snapshot change), `task differential`, `task lint:fc`, `cargo lint`, `task format:check`, `task unused`.\n\nCloses #211",
          "timestamp": "2026-11-25T15:14:21+01:00",
          "tree_id": "d53dcd68afde01385ef6b3ba778069f24046ec7e",
          "url": "https://github.com/romnn/progeny/commit/7bb7db4dacffef0369a9706a0a7d19b6ceb699cd"
        },
        "date": 1795617934932,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126971069539,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3189.226493835449,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1758.4141597747803,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 33.508698,
            "range": "± 0.07",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3052.403645515442,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42410125328,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1088.0734481811523,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 610.1061515808105,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 11.067506666666667,
            "range": "± 0.09",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1215.47265625,
            "range": "± 0.3",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2634583172,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.476806640625,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 54.49510669708252,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.8283619999999999,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.484375,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "1d0bd628d47da23605df8359770c6d1f2f94dca4",
          "message": "fix(support): decode a configured hash map leniently and lint every configuration choice (#214)\n\nWith `map = \"hash-map\"`, a generated crate did not compile under the default lenient decoding when a response type had a map member, because the shipped lenient decoder had no `HashMap` impl. It now gets one exactly where `IndexMap` gets its impl: only when the output uses a map and the configuration chose that kind, so a default crate still never names `HashMap`, which a consumer may ban for its iteration order.\n\nNo gate had caught it, because every generated crate the gates build used the default configuration apart from the example. `example --lint`, which every `generated crates on Rust …` job runs, now also lints a small fixture, `corpus/example/choices.yaml`, in three configurations. Together they cover every map kind, date-time crate and `unknown-fields` value, with uuid, bytes and `by-format` integers on in all three. That adds a few seconds per job on a warm target.\n\nGenerated crates are now linted beside an empty `clippy.toml`. Clippy reads the nearest one above a crate, so they used to be linted under this repository's own policy, which bans `HashMap`, instead of the way a consumer with no configuration lints them.\n\n## Validation\n\n- `task corpus:lint TOOLCHAIN=1.88` and stable: before the fix the `hash-map` case fails with `E0277 HashMap<String, String>: Lenient` on both; after it, all three cases lint clean.\n- A render test that a `hash-map` configuration ships the impl and a default one never mentions `HashMap`.\n- `cargo nextest run -p progeny -p xtask --all-features`, `task corpus` (81/81, no snapshot change), `task differential`, `task payloads`, `task example`, `task lint:fc`, `cargo lint`, `task format:check`, `task unused`.\n\nCloses #213",
          "timestamp": "2026-11-25T17:48:10+01:00",
          "tree_id": "0c0fa55f364a352e89f9e428500be065d0c0b27a",
          "url": "https://github.com/romnn/progeny/commit/1d0bd628d47da23605df8359770c6d1f2f94dca4"
        },
        "date": 1795627151193,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126967134032,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3189.227195739746,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1756.1015224456787,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 33.995110000000004,
            "range": "± 0.84",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3051.385416030884,
            "range": "± 0.3",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42428498389,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1088.0788955688477,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 612.3926582336426,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 11.279555000000002,
            "range": "± 0.24",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1215.6627597808838,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2634742318,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.476806640625,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 54.49510669708252,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.8193486666666666,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.2252597808838,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "d03735c0d67a5496b4f6613b79bfa8a93e4cc8f3",
          "message": "docs: add a changelog with the user-facing changes since v0.0.2 (#215)\n\nAdds `CHANGELOG.md` in the format micromux, agentmux and cooldown use: `## Unreleased`, then one section per tag back to v0.0.2, each a list of bold one-line entries for changes users of the generated code, the CLI or the configuration notice, breaking ones marked. CI, xtask gates, tests, refactors and dependency bumps are left out.\n\n`AGENTS.md` gains the rule that a pull request with a user-facing change adds its bullet under `## Unreleased`, and `.bumpversion.toml` commits `CHANGELOG.md` with each version bump.\n\nValidation: every config key, value and API name the entries cite checked against the code at its tag; `typos CHANGELOG.md`.",
          "timestamp": "2026-11-25T18:47:14+01:00",
          "tree_id": "be45543f9d07b922a4b98fb0c22c654793f1f5df",
          "url": "https://github.com/romnn/progeny/commit/d03735c0d67a5496b4f6613b79bfa8a93e4cc8f3"
        },
        "date": 1795630628915,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126966839278,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3189.205894470215,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1751.090874671936,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 26.772896666666664,
            "range": "± 0.18",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3050.588541030884,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42427342310,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1088.0881118774414,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 611.3541669845581,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 8.812579666666666,
            "range": "± 0.06",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1216.571614265442,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2634888304,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.47380065917969,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 54.00239562988281,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.6413716666666667,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.53515625,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "romnn",
            "username": "romnn"
          },
          "committer": {
            "email": "roman.dahm@gmx.de",
            "name": "romnn",
            "username": "romnn"
          },
          "distinct": true,
          "id": "efe932504f7d34505ffcb6b1ee965d67af651967",
          "message": "fix(release): keep the quick start's version pin current",
          "timestamp": "2026-11-25T19:02:41+01:00",
          "tree_id": "276155b9f643d8a4d3a62c32875521db4af7e647",
          "url": "https://github.com/romnn/progeny/commit/efe932504f7d34505ffcb6b1ee965d67af651967"
        },
        "date": 1795632547055,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126968116625,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3189.2123641967773,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1749.8908281326294,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 27.082426666666667,
            "range": "± 0.46",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3049.877603530884,
            "range": "± 1",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42421570555,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1088.0881118774414,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 611.3541669845581,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 9.028678999999999,
            "range": "± 0.07",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1216.552083015442,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2635016244,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.47380065917969,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 54.002448081970215,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.6634146666666667,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.4348955154419,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "romnn",
            "username": "romnn"
          },
          "committer": {
            "email": "roman.dahm@gmx.de",
            "name": "romnn",
            "username": "romnn"
          },
          "distinct": true,
          "id": "53e09c38b385525253f361f3f9cac8b3762b9416",
          "message": "Bump version: 0.0.5 → 0.1.0",
          "timestamp": "2026-11-25T19:03:18+01:00",
          "tree_id": "a35f8440245604b2d7d5c5d9f7a58d777054cf78",
          "url": "https://github.com/romnn/progeny/commit/53e09c38b385525253f361f3f9cac8b3762b9416"
        },
        "date": 1795634502944,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126974072743,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3189.2123641967773,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1749.8908290863037,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 27.886439333333332,
            "range": "± 0.08",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3051.3984375,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42425465142,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1088.0944900512695,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 612.301887512207,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 9.071465666666667,
            "range": "± 0.03",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1217.079426765442,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2634691688,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.47380065917969,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 54.0024471282959,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.6639206666666667,
            "range": "± 0.01",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.24609375,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "aeb986a235bb31934d21c5dee967cb12691629ed",
          "message": "docs(client): document and test the generated client over a unix socket (#219)\n\n* docs(client): document and test the generated client over a unix socket\n\n* docs(client): take the socket base url's path as the prefix before the operation paths",
          "timestamp": "2026-11-28T16:05:32+01:00",
          "tree_id": "f76905288758b2cc0407a4a42a46ddbaa601a83b",
          "url": "https://github.com/romnn/progeny/commit/aeb986a235bb31934d21c5dee967cb12691629ed"
        },
        "date": 1795880598210,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126963613778,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3189.2448959350586,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1747.9836702346802,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 33.874240666666665,
            "range": "± 0.08",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8573C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3050.66796875,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42425128124,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1088.0890731811523,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 610.5963468551636,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 11.401994000000002,
            "range": "± 0.03",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8573C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1216.411458015442,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2634966364,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.47517395019531,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 54.12937831878662,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.8357056666666667,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8573C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.2955722808838,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "00fdcc7e86b504fc0bc62329beb625d065be7407",
          "message": "feat(normalize): read swagger 2.0 documents natively (#221)\n\n* feat(normalize): read swagger 2.0 documents natively\n\n* fix(normalize): address the swagger review: distinct form findings, kept parameter lists, honest discriminator wording\n\n* fix(normalize): choose a swagger form's fields once and word the composed discriminator's loss\n\n* fix(normalize): state only what the swagger source says about a discriminator base\n\n* fix(normalize): drop the discriminator finding's claim about which definitions the mapping names",
          "timestamp": "2026-11-28T21:49:47+01:00",
          "tree_id": "5f88847769e0862f1502849199a631a24862db43",
          "url": "https://github.com/romnn/progeny/commit/00fdcc7e86b504fc0bc62329beb625d065be7407"
        },
        "date": 1795900814357,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126963231943,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3189.263282775879,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1752.359031677246,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 26.786995666666666,
            "range": "± 0.22",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3051.322916030884,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42425006805,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1088.0871353149414,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 608.6511507034302,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 9.230196333333334,
            "range": "± 0.09",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1216.93359375,
            "range": "± 0.8",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2634625077,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.47398376464844,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.98680114746094,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.6622916666666666,
            "range": "± 0.01",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.6536455154419,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "c2552a86315efc314e6e146892dab7d64202b8e3",
          "message": "fix(api): report an operation server the client cannot use for lack of a default (#224)\n\n* fix(api): report an operation server the client cannot use for lack of a default\n\n* fix(api): settle an operation server where it is declared, reporting a shared one once\n\n* fix(api): settle a server only for an operation that is generated",
          "timestamp": "2026-11-28T23:19:15+01:00",
          "tree_id": "4a75870c426fadaa8b9877289515ffcd2cd0cc4a",
          "url": "https://github.com/romnn/progeny/commit/c2552a86315efc314e6e146892dab7d64202b8e3"
        },
        "date": 1795906586426,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126976541751,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3189.2182388305664,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1748.6353855133057,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 32.92755499999999,
            "range": "± 0.17",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8573C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3051.322916030884,
            "range": "± 1.2",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42432151493,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1088.0890731811523,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 609.4699077606201,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 11.019379333333333,
            "range": "± 0.02",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8573C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1215.7890625,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2634738668,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.47517395019531,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 54.12937831878662,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.8167203333333334,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon Platinum 8573C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.2838535308838,
            "range": "± 0.4",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; INTEL(R) XEON(R) PLATINUM 8573C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "243bd039c828b58e5193b6c944f28390e3f8e690",
          "message": "fix(api): report a parameter repeated within one parameter list (#225)\n\n* fix(api): report a parameter repeated within one parameter list\n\n* fix(resolve): report a repeated parameter once per list as repeated-parameter\n\n* fix(resolve): reuse the resolved parameter reference and mark new breakage classes breaking",
          "timestamp": "2026-11-29T01:27:42+01:00",
          "tree_id": "25769742aa961b1efc35e2ecedce5cda6c59d2c6",
          "url": "https://github.com/romnn/progeny/commit/243bd039c828b58e5193b6c944f28390e3f8e690"
        },
        "date": 1795913624064,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126959436129,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3189.2448959350586,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1746.9026832580566,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 30.476448,
            "range": "± 0.37",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 9V74\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 9V74 80-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3052.837239265442,
            "range": "± 1.4",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 9V74 80-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42424935463,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1088.0890731811523,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 609.4699077606201,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 9.443922666666667,
            "range": "± 0.23",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 9V74\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 9V74 80-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1217.3736972808838,
            "range": "± 0.7",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 9V74 80-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2634381505,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.47517395019531,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 54.12937831878662,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.6717623333333332,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 9V74\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 9V74 80-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.3059892654419,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 9V74 80-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "6562eeaa6d3c5b5987b05dffbb8451ab489afad6",
          "message": "fix(shape): report a discriminator mapping that is not read as a union (#227)\n\n* fix(shape): report a discriminator mapping that is not read as a union\n\n* fix(shape): word a declined discriminator mapping by what the classifier checks\n\n* fix(shape): read a part's mapping before building its closure",
          "timestamp": "2026-11-29T02:14:40+01:00",
          "tree_id": "852b20bf6a199de11104d3d5c18b83ac64f8d1e2",
          "url": "https://github.com/romnn/progeny/commit/6562eeaa6d3c5b5987b05dffbb8451ab489afad6"
        },
        "date": 1795916675332,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126960101294,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3189.259895324707,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1754.1018447875977,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 26.220287000000003,
            "range": "± 0.06",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3051.1796875,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42423516675,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1088.0746841430664,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 608.8427743911743,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 8.814543333333333,
            "range": "± 0.11",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1217.02734375,
            "range": "± 0.1",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2634671113,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.47398376464844,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 54.01889610290527,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.6547776666666666,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.6796875,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "romnn",
            "username": "romnn"
          },
          "committer": {
            "email": "roman.dahm@gmx.de",
            "name": "romnn",
            "username": "romnn"
          },
          "distinct": true,
          "id": "5f8a046f663949c02fc7674473b4d7491193f4b7",
          "message": "Bump version: 0.1.0 → 0.2.0",
          "timestamp": "2026-11-29T03:17:37+01:00",
          "tree_id": "c68362498d5cd76c5da75736a69557419f1fbc28",
          "url": "https://github.com/romnn/progeny/commit/5f8a046f663949c02fc7674473b4d7491193f4b7"
        },
        "date": 1795920466701,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126953739698,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3189.2448959350586,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1748.6517190933228,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 33.007925666666665,
            "range": "± 0.21",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3050.8203125,
            "range": "± 2",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42422896742,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1088.0890731811523,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 612.1510744094849,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 10.973661666666667,
            "range": "± 0.08",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1215.884114265442,
            "range": "± 0.8",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2634503621,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.47517395019531,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 54.12937831878662,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.8203333333333335,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.4127597808838,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "80c85f0d46d788d775bcb0976639c8187b1ec3a9",
          "message": "docs(site): move to the recto theme and improve reading and navigation (#228)\n\n* docs(site): move to the recto theme and improve reading and navigation\n\nThe site now uses the recto theme instead of hugo-book. illumine\nhighlights the code blocks after the build, with code-review's\ntree-sitter highlighter, and pagefind indexes the pages.\n`task docs:build` runs all three, and `task docs:serve` previews the\nsite through illumine's highlighting proxy. Hugo, illumine and pagefind\ncome from mise.\n\nThe content uses the theme's new features: anchors on every CLI flag,\ndiagnostic class and rejection reason, install tabs, file names on code\nblocks, page descriptions, and a Markdown copy of every page indexed by\nllms.txt. Cross-page links resolve with ref, so they stay absolute in\nthe Markdown copies, and pages show when they last changed.\n\n* docs(site): search with the recto theme's own index instead of pagefind",
          "timestamp": "2026-11-30T00:11:36+01:00",
          "tree_id": "d798230f1d6452f79846285bcdd9d982db17c038",
          "url": "https://github.com/romnn/progeny/commit/80c85f0d46d788d775bcb0976639c8187b1ec3a9"
        },
        "date": 1795995695863,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126978256291,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3189.259895324707,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1754.1018438339233,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 26.239238333333333,
            "range": "± 0.23",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3051.77734375,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42426286147,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1088.0746841430664,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 608.8427743911743,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 8.862988999999999,
            "range": "± 0.04",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1216.8697910308838,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2634640233,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.47398376464844,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.86286163330078,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.6353766666666667,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.2994785308838,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "0d88e92bc5edaf6137395c6ad8ac0ffd29acadab",
          "message": "docs(adr): record architecture decisions and tighten release tooling (#229)\n\n* build(release): link mimalloc on musl and tidy workspace and release tooling\n\n* docs(adr): record progeny's architecture decisions",
          "timestamp": "2026-11-30T02:19:56+01:00",
          "tree_id": "c29201b42d86a66636b83bc1f96c43b36f70960b",
          "url": "https://github.com/romnn/progeny/commit/0d88e92bc5edaf6137395c6ad8ac0ffd29acadab"
        },
        "date": 1796003442380,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126943121577,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3189.2448959350586,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1751.6283588409424,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 31.637815333333336,
            "range": "± 0.04",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 9V74\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 9V74 80-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3051.9375,
            "range": "± 1.4",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 9V74 80-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42426695716,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1088.0890731811523,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 610.5963478088379,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 10.406750666666667,
            "range": "± 0.09",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 9V74\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 9V74 80-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1217.2994785308838,
            "range": "± 1.2",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 9V74 80-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2634420361,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.47517395019531,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 54.10852336883545,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.7751556666666666,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 9V74\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 9V74 80-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.4713535308838,
            "range": "± 0",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 9V74 80-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "643acf9348bf7be7838e9bc3cf02bf3fbbfb4019",
          "message": "docs(site): use the latest recto theme (#230)",
          "timestamp": "2026-11-30T15:11:01+01:00",
          "tree_id": "c7b3529b60bb3aaba607ae14680c6d384c4a60e7",
          "url": "https://github.com/romnn/progeny/commit/643acf9348bf7be7838e9bc3cf02bf3fbbfb4019"
        },
        "date": 1796049851941,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126970080035,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3189.2448959350586,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1746.902717590332,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 38.00669466666667,
            "range": "± 0.58",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3050.40625,
            "range": "± 1.2",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42427552808,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1088.0890731811523,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 610.8014297485352,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 13.809958333333332,
            "range": "± 0.18",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1216.3893222808838,
            "range": "± 0.2",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2634487723,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.47517395019531,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 53.73105716705322,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.9867963333333334,
            "range": "± 0.01",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"EPYC 7763\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.40625,
            "range": "± 0.5",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; AMD EPYC 7763 64-Core Processor; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "roman.dahm@gmx.de",
            "name": "Roman Dahm",
            "username": "romnn"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "e67738898d66d06c771884c389f8b8543acab08b",
          "message": "fix(generate): avoid warnings in deprecated union conversions (#232)",
          "timestamp": "2026-12-02T15:13:44+01:00",
          "tree_id": "1bbbc5cb25248ccaee641b46fa9f3b0fa3988e52",
          "url": "https://github.com/romnn/progeny/commit/e67738898d66d06c771884c389f8b8543acab08b"
        },
        "date": 1796222745560,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "okta.hand-written instructions",
            "value": 126983804332,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak heap",
            "value": 3189.2266006469727,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written average heap",
            "value": 1760.5661220550537,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written cpu",
            "value": 27.580160666666668,
            "range": "± 0.11",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "okta.hand-written peak rss",
            "value": 3051.940103530884,
            "range": "± 0.7",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"okta\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written instructions",
            "value": 42413753664,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak heap",
            "value": 1088.087287902832,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written average heap",
            "value": 608.5952243804932,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written cpu",
            "value": 8.910366,
            "range": "± 0.01",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "oxide.hand-written peak rss",
            "value": 1217.473958015442,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"oxide\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written instructions",
            "value": 2634725665,
            "unit": "count",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"instructions\",\"label\":\"Instructions (cachegrind)\"},\"version\":1},\"text\":\"one cachegrind run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak heap",
            "value": 93.47792053222656,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak heap\",\"label\":\"Peak heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written average heap",
            "value": 54.105666160583496,
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\",\"valgrind\":\"valgrind-3.22.0\"},\"metric\":{\"direction\":\"lower\",\"id\":\"average heap\",\"label\":\"Average heap (massif)\"},\"version\":1},\"text\":\"one massif run; valgrind-3.22.0; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written cpu",
            "value": 0.6541846666666667,
            "range": "± 0",
            "unit": "s",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"cpu\":\"Xeon 6975P-C\",\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"cpu\",\"label\":\"CPU time\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          },
          {
            "name": "petstore-31.hand-written peak rss",
            "value": 324.9388017654419,
            "range": "± 0.6",
            "unit": "MiB",
            "extra": "{\"benchtrail\":{\"dimensions\":{\"document\":\"petstore-31\",\"strategy\":\"hand-written\"},\"environment\":{\"rustc\":\"rustc 1.100.0 (0ef1bc386 2026-11-09)\"},\"metric\":{\"direction\":\"lower\",\"id\":\"peak rss\",\"label\":\"Peak RSS\"},\"version\":1},\"text\":\"3 kept, 0 discarded; Intel(R) Xeon(R) 6975P-C; rustc 1.100.0 (0ef1bc386 2026-11-09)\"}"
          }
        ]
      }
    ]
  }
}