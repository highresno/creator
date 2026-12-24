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
    await s.graph();
  },
  nodes_large: async (s) => {
    await s.graph();
    for (const name of ["Add Math node", "Add Curves node", "Add Repeat node"]) await s.node(name);
    await s.command("Arrange nodes", "nodesHost");
    await s.press("nodesHost", "f", 2);
  },
  layer_menu: async (s) => {
    await s.command("New solid");
    const [x, y] = await s.clip();
    await s.page.mouse.click(x, y, { button: "right" });
  },
  media_grid: async (s) => {
    await s.media();
  },
  media_menu: async (s) => {
    const { panel } = await s.media();
    await panel.locator("[data-id]").nth(3).click({ button: "right" });
  },
  media_empty_menu: async (s) => {
    const { page, corner } = await s.media();
    await page.mouse.click(corner[0] - 300, corner[1] - 40, { button: "right" });
  },
  media_offers: async (s) => {
    const { page } = await s.media();
    await page.locator("#mediaHead #q").fill("type");
  },
  media_chip: async (s) => {
    const { page } = await s.media();
    await page.locator("#mediaHead #q").fill("type");
    await page.waitForTimeout(300);
    for (const key of ["ArrowDown", "Enter"]) await page.keyboard.press(key);
    await page.waitForTimeout(300);
    await page.keyboard.type("te");
  },
  media_list: async (s) => {
    await s.media();
    await s.command("Media: List");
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
    // Three comps, a picture and a film, two bins, and the picture picked.
    media: async () => {
      await page.evaluate(() => {
        CreateShowEditor("media");
        for (let i = 1; i <= 3; i++) CreateMedia.addComp({ name: `Comp ${i}`, quiet: true });
      });
      const panel = page.locator("#mediaHost");
      for (const name of ["Footage", "Music"]) {
        await panel.locator("#bNewBin").click();
        await page.waitForTimeout(200);
        await page.keyboard.type(name);
        await page.keyboard.press("Enter");
      }
      await panel.locator("[data-id]").nth(3).click();
      await page.waitForTimeout(500);
      const box = await panel.locator("#content").boundingBox();
      return { page, panel, corner: [box.x + box.width, box.y + box.height] };
    },
    // A solid with a graph on it: a blur and a glow in the chain, the panel under the viewer.
    graph: async () => {
      for (const name of ["New solid", "effect nodes", "Show Nodes"]) await scene.command(name);
      for (const name of ["Add Gaussian Blur node", "Add Glow node"]) await scene.node(name);
      await scene.command("Arrange nodes", "nodesHost");
      await scene.press("nodesHost", "f", 2);
    },
    // A new node hangs on the pointer; the wire it is over takes it.
    node: async (name) => {
      await scene.command(name, "nodesHost");
      const at = await page.evaluate(() => {
        const nodes = [...document.querySelectorAll("#nodesHost .ng-node")];
        const out = nodes.find((n) => n.textContent.startsWith("Output")).getBoundingClientRect();
        return [out.left - 20, out.top + 6];
      });
      await page.mouse.move(at[0], at[1], { steps: 4 });
      await page.waitForTimeout(100);
      await page.mouse.click(at[0], at[1]);
      await page.waitForTimeout(300);
    },
    search: async (text, panel = "timeline") => {
      await spot(panel);
      await page.keyboard.press("Control+Space");
      await page.waitForTimeout(250);
      await page.keyboard.type(text);
      await page.waitForTimeout(250);
    },
    command: async (name, panel) => {
      await scene.search(name, panel);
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
