import json
import os
import random
import sys

random.seed(4)
out = os.path.join(sys.argv[1], "76561198000000001", "profile1", "saves", "history")
os.makedirs(out, exist_ok=True)
start = {"IRONCLAD": "BURNING_BLOOD", "SILENT": "RING_OF_THE_SNAKE", "NECROBINDER": "BOUND_PHYLACTERY"}
relics = ["ANCHOR", "LANTERN", "BAG_OF_PREPARATION", "VAJRA", "ORICHALCUM", "SHURIKEN", "PEN_NIB"]
cards = ["BASH", "POMMEL_STRIKE", "SHRUG_IT_OFF", "BACKFLIP", "DRAIN_POWER", "FEAR", "INFLAME", "OFFERING"]
foes = ["VANTOM_BOSS", "PHROG_PARASITE_ELITE", "FUZZY_WURM_CRAWLER_WEAK", "KNOWLEDGE_DEMON_BOSS"]
for i in range(34):
    hero = random.choice(list(start))
    win = random.random() < 0.4
    at = int(sys.argv[2]) - i * 41000
    floors = 49 if win else random.randint(6, 44)
    acts = [[{"map_point_type": "monster"}] * min(17, floors - k * 17) for k in range((floors + 16) // 17)]
    me = {"id": 76561198000000001, "character": "CHARACTER." + hero, "deck": [{"id": "CARD." + c} for c in random.sample(cards, 5)] * 4, "relics": [{"id": "RELIC." + r} for r in [start[hero]] + random.sample(relics, 4)]}
    run = {"schema_version": 12, "start_time": at, "run_time": random.randint(1500, 6500), "win": win, "was_abandoned": i == 5, "ascension": random.randint(0, 10), "killed_by_encounter": "NONE.NONE" if win else "ENCOUNTER." + random.choice(foes), "killed_by_event": "NONE.NONE", "map_point_history": acts, "players": [me] if i % 6 else [{"id": 5, "character": "CHARACTER.DEFECT"}, me]}
    if i == 5:
        run["win"] = False
    with open(os.path.join(out, f"{at}.run"), "w", encoding="utf8") as f:
        json.dump(run, f)
