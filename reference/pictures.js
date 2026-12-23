// Takes the reference pictures from the prototype. Needs its test build on port 8766:
//   git worktree add ../prototype prototype && cd ../prototype && python3 build.py --test && python3 -m http.server 8766 -d dist
//   NODE_PATH=$(npm root -g) node reference/pictures.js [name]
const { chromium } = require("playwright");
const path = require("path");

const OUT = path.join(__dirname, "pictures");
const only = process.argv[2];

const scenes = {
  empty: async () => {},
  one_solid: async (s) => {
    await s.command("New solid");
  },
  three_layers: async (s) => {
    for (const name of ["New solid", "New empty", "New solid"]) await s.command(name);
  },
  effects: async (s) => {
    await s.command("New solid");
    await s.command("Gaussian Blur");
    await s.command("Curves");
    await s.command("Gradient Map");
  },
  keyframes: async (s) => {
    await s.command("New solid");
    await s.command("Keyframe Position");
    await s.command("Keyframe Opacity");
    await s.press("timeline", "ArrowRight", 30);
    await s.command("Keyframe Position");
  },
  text_layer: async (s) => {
    await s.command("New text layer");
  },
  vector_layer: async (s) => {
    await s.command("New vector layer");
  },
  search: async (s) => {
    await s.command("New solid");
    await s.search("blur");
  },
  nodes: async (s) => {
    await s.command("New solid");
    await s.command("New Effect Nodes");
  },
  layer_menu: async (s) => {
    await s.command("New solid");
    const [x, y] = await s.clip();
    await s.page.mouse.click(x, y, { button: "right" });
  },
  settings: async (s) => {
    await s.command("New solid");
    await s.command("Settings");
  },
};

async function open(browser) {
  const page = await browser.newPage({ viewport: { width: 1600, height: 900 } });
  await page.goto("http://localhost:8766/test.html");
  await page.waitForTimeout(2000);
  const spot = async (panel) => {
    const id = panel === "timeline" ? "timelineHost" : panel;
    const box = await page.evaluate((id) => {
      const b = document.getElementById(id).getBoundingClientRect();
      return [b.left, b.top, b.width, b.height];
    }, id);
    await page.mouse.move(box[0] + box[2] * 0.7, box[1] + box[3] * 0.8);
  };
  const scene = {
    page,
    search: async (text) => {
      await spot("timeline");
      await page.keyboard.press("Control+Space");
      await page.waitForTimeout(250);
      await page.keyboard.type(text);
      await page.waitForTimeout(250);
    },
    command: async (name) => {
      await scene.search(name);
      await page.keyboard.press("Enter");
      await page.waitForTimeout(400);
    },
    press: async (panel, key, times = 1) => {
      await spot(panel);
      for (let i = 0; i < times; i++) await page.keyboard.press(key);
    },
    clip: () =>
      page.evaluate(() => {
        const b = document.querySelector("#timelineHost .tl-clip,#timelineHost [class*=clip]").getBoundingClientRect();
        return [b.left + 80, b.top + b.height / 2];
      }),
  };
  return scene;
}

(async () => {
  const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
  for (const [name, build] of Object.entries(scenes)) {
    if (only && only !== name) continue;
    const scene = await open(browser);
    try {
      await build(scene);
      await scene.page.waitForTimeout(500);
    } catch (e) {
      console.log(name, "failed:", e.message.split("\n")[0]);
    }
    await scene.page.screenshot({ path: path.join(OUT, `${name}.png`) });
    console.log(name, await scene.page.evaluate(() => __d.layers.map((l) => l.name).join(", ")));
    await scene.page.close();
  }
  await browser.close();
})();
