// Run with Node and playwright-core on Windows. No Apple services or USB needed.
const {chromium} = require("playwright-core");
const {pathToFileURL} = require("node:url");
const assert = require("node:assert/strict");

(async () => {
  const browser = await chromium.launch({channel:"msedge",headless:true});
  try {
    const page = await browser.newPage({viewport:{width:910,height:720},colorScheme:"dark"});
    page.setDefaultTimeout(3500);
    const errors = [];
    page.on("pageerror", err => errors.push(err.message));
    await page.addInitScript(() => {
      const handlers = {};
      window.mock = {devices:[{name:"Test iPhone",udid:"never-display"}],fault:"ACCOUNT_LOCKED",answers:[]};
      window.__TAURI__ = {
        event:{listen:async (key,cb) => handlers[key]=cb},
        core:{invoke:async (cmd,args) => {
          if(cmd==="get_latest_release") return {version:"3.2.0",size:13717977};
          if(cmd==="list_usb_devices") return mock.devices;
          if(cmd==="start_install"){
            mock.profile = args.profile;
            if(args.password!=="dummy-pass") throw "CREDENTIALS";
            handlers["sideload-log"]({payload:"IPA ready"});
            handlers["sideload-log"]({payload:"Signing in to Apple ID..."});
            handlers["sideload-log"]({payload:"C:/private/never-display"});
            if(mock.ask) {
              handlers["install-prompt"]({payload:{id:123,certificate:mock.cert}});
              await new Promise(resolve=>mock.done=resolve);
            }
            if(mock.fault) throw mock.fault;
          }
          if(cmd==="answer_prompt"){ mock.answers.push(args.value); mock.done(); }
          if(cmd==="open_recovery") mock.recovery=true;
        }}
      };
    });
    await page.goto(pathToFileURL(require("node:path").resolve("ui/index.html")).href);
    const submit=async () => {
      await page.fill("#appleId","tester@example.com");
      await page.fill("#password","dummy-pass");
      await page.click("#install");
    };
    assert.equal(await page.textContent("#budget"), "4 App IDs");
    await page.check('input[value="3id"]');
    assert.equal(await page.textContent("#budget"), "3 App IDs");
    await submit();
    await page.waitForSelector("#recover");
    assert.equal(await page.evaluate(()=>mock.profile), "3id");
    assert.match(await page.textContent("#title"),/locked/);
    assert.equal(await page.inputValue("#password"),"");
    assert.equal(await page.locator(".failed").innerText(),"Sign in");
    assert.doesNotMatch(await page.textContent("body"),/never-display|dummy-pass/);
    await page.click("#recover");
    assert(await page.evaluate(()=>mock.recovery));
    if (process.env.SCREENSHOTS) await page.screenshot({path:"locked.png"});
    await page.evaluate(()=>mock.fault="APP_LIMIT");
    await submit(); await page.click("#useCore");
    assert.equal(await page.locator("input:checked").getAttribute("value"),"core");
    await page.evaluate(()=>{mock.ask=true;mock.fault="CODE_CANCELLED"});
    await submit(); await page.fill("#otp","11x");
    assert(await page.isDisabled("#confirmPrompt"));
    assert(await page.isDisabled("#install"));
    assert(await page.isDisabled("#profiles input:checked"));
    await page.keyboard.press("Escape");
    await page.waitForSelector("dialog",{state:"hidden"});
    assert.equal(await page.inputValue("#otp"),"");
    await page.evaluate(()=>{mock.cert="certificate ending in abc";mock.fault="CERT_CANCELLED"});
    await submit(); await page.click("#cancelPrompt");
    await page.evaluate(()=>{mock.cert=null;mock.fault=null});
    await submit(); await page.fill("#otp","012345"); await page.keyboard.press("Enter");
    await page.waitForSelector("#notice.success");
    assert.deepEqual(await page.evaluate(()=>mock.answers),["","","012345"]);
    assert.doesNotMatch(await page.textContent("#log"),/tester@|dummy-pass|012345/);
    await page.evaluate(()=>{mock.ask=false;mock.fault="a private never-display string"});
    await submit();
    assert.doesNotMatch(await page.textContent("body"),/never-display/);
    await page.emulateMedia({colorScheme:"light"});
    await page.setViewportSize({width:440,height:600});
    await page.evaluate(()=>mock.devices=[]);
    await page.click("#refreshUSB");
    assert(await page.isDisabled("#install"));
    assert(await page.evaluate(()=>document.documentElement.scrollWidth <= innerWidth));
    if (process.env.SCREENSHOTS) await page.screenshot({path:"compact.png",fullPage:true});
    await page.evaluate(()=>mock.devices=[{name:"A"},{name:"B"}]);
    await page.click("#refreshUSB");
    assert.match(await page.innerText("#deviceTitle"),/Multiple/);
    assert(await page.isDisabled("#install"));
    assert.deepEqual(errors,[]);
    console.log("PASS lockout, log privacy, profile, verification, cancellation, certificate, success, unknown errors, compact layout and USB gating");
  } finally { await browser.close(); }
})().catch(e=>{console.error(e);process.exitCode=1});
