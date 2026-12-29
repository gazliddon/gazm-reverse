"""Find explicit 6809 data accesses in a Gazm source index, including word overlaps."""
import argparse
from collections import Counter
import json
from pathlib import Path


def address(target, name):
    if name.startswith(("$", "0x")):
        value = int(name.removeprefix("$"), 16)
    else:
        values = {s["value"] for s in target["symbols"]
                  if name in (s["name"], s["qualified"]) and s["role"] != "Reference"}
        if len(values) != 1:
            raise ValueError("Unknown or ambiguous symbol. Use a scoped name or hex address.")
        value = values.pop()
    if not isinstance(value, int) or not 0 <= value <= 0xffff:
        raise ValueError("Expected a 16-bit address")
    return value


def find(target, addr, dp=None):
    if target["cpu"] != "Cpu6809":
        raise ValueError("Select a Cpu6809 target")
    if dp is not None and not 0 <= dp <= 255:
        raise ValueError("DP must be one byte")
    if "memory_6809" not in target:
        raise ValueError("Re-export the index with the 6809 memory classifier")
    for row in target["writes"]:
        mem = row.get("memory")
        if not mem:
            continue
        # DP applies to the starting byte only. Word operations can cross pages.
        direct = mem["mode"] == "Direct"
        for offset in range(mem["width"]):
            start = (addr - offset) & 0xffff
            if mem["operand"] != (start & 255 if direct else start):
                continue
            page = start >> 8 if direct else None
            if direct and dp is not None and page != dp:
                continue
            yield dict(**mem, pc=row["logical"]["start"], physical=row["physical"]["start"],
                       source=row["origin"]["source"], required_dp=page, byte_offset=offset)
            break


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("index", type=Path)
    parser.add_argument("symbol", help="Symbol, scoped name or hex address such as 0x2456")
    parser.add_argument("--target")
    parser.add_argument("--dp", type=lambda text: int(text.removeprefix("$"), 16),
                        help="Filter by assumed DP in hex, e.g. 98")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()
    try:
        doc = json.loads(args.index.read_text(encoding="utf-8"))
        targets = [t for t in doc["targets"] if t["cpu"] == "Cpu6809"
                   and (args.target is None or args.target == t["target"])]
        if len(targets) != 1:
            parser.error("Select exactly one 6809 target with --target")
        target = targets[0]
        addr = address(target, args.symbol)
        rows = list(find(target, addr, args.dp))
    except (ValueError, OSError, KeyError) as e:
        parser.error(str(e))
    counts = Counter((r["access"] for r in rows))
    if args.json:
        print(json.dumps(dict(target=target["target"], address=addr, assumed_dp=args.dp,
                              counts=counts, sites=rows), indent=2))
        return
    print(f"{target['target']}  {args.symbol} (${addr:04X})  {len(rows)} candidate instructions")
    for r in rows:
        loc = r["source"]
        condition = "" if r["required_dp"] is None else f" if DP=${r['required_dp']:02X}"
        print(f"${r['pc']:04X}  {r['mnemonic'].upper():7} {r['access']:18} {r['width']}B  "
              f"{loc.get('file','?')}:{loc.get('line','?')}{condition}")
    print("  ".join(f"{name} {count}" for name, count in sorted(counts.items())))


if __name__ == "__main__":
    main()
