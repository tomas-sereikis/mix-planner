"""Fills in the App Store page of the version in Cargo.toml: texts of listing.json, pictures and film of demo/store.sh, the build of store.sh.

python3 store/publish.py [submit]        `submit` also sends it to Apple's review
The keys folder holds asc.py, which signs the requests.
"""
import hashlib, json, os, re, subprocess, sys, time, urllib.request
from pathlib import Path

ROOT = Path(__file__).parent.parent
KEYS = os.environ.get("MIXPLANNER_KEYS", os.path.expanduser("~/.config/mix-planner-signing"))
sys.path.insert(0, KEYS)
from asc import call

BUNDLE, OTHER_APP = "com.tomassereikis.mixplanner", "6829248379"
TEXT = json.loads((ROOT / "store/listing.json").read_text())
VERSION = re.search(r'^version = "(.*)"', (ROOT / "Cargo.toml").read_text(), re.M)[1]
MEDIA = ROOT / "target/store"
# China wants declarations to its authorities first
WITHOUT = {"CHN"}


def ask(method, path, body=None, fine=()):
    code, answer = call(method, path, body)
    if code >= 300 and code not in fine:
        sys.exit(f"{method} {path}: {code}\n" + json.dumps(answer.get("errors", answer), indent=1))
    return answer


def change(kind, id, attributes=None, **related):
    data = {"type": kind, "id": id}
    if attributes: data["attributes"] = attributes
    if related: data["relationships"] = {k: {"data": v} for k, v in related.items()}
    return ask("PATCH", f"/v1/{kind}/{id}", {"data": data})


def new(kind, attributes=None, version="v1", included=None, **related):
    data = {"type": kind, "relationships": {k: {"data": v} for k, v in related.items()}}
    if attributes: data["attributes"] = attributes
    return ask("POST", f"/{version}/{kind}", {"data": data, **({"included": included} if included else {})})["data"]


def ref(kind, id): return {"type": kind, "id": id}
def only(keys): return {k: TEXT[k] for k in keys}


def upload(kind, set_kind, set_id, file, **more):
    raw = file.read_bytes()
    made = new(kind, {"fileName": file.name, "fileSize": len(raw), **more}, **{set_kind[:-1]: ref(set_kind, set_id)})
    for part in made["attributes"]["uploadOperations"]:
        headers = {h["name"]: h["value"] for h in part["requestHeaders"]}
        urllib.request.urlopen(urllib.request.Request(part["url"], raw[part["offset"] : part["offset"] + part["length"]], headers, method=part["method"])).read()
    change(kind, made["id"], {"uploaded": True, "sourceFileChecksum": hashlib.md5(raw).hexdigest()})
    print("sent", file.name)
    return made["id"]


def media(localization):
    for name, sets, kind, attribute, type_, files, more in [
        ("pictures", "appScreenshotSets", "appScreenshots", "screenshotDisplayType", "APP_DESKTOP", sorted(MEDIA.glob("[1-9].png")), {}),
        ("film", "appPreviewSets", "appPreviews", "previewType", "DESKTOP", [MEDIA / "preview.mp4"], {"mimeType": "video/mp4", "previewFrameTimeCode": "00:00:16:00"}),
    ]:
        have = ask("GET", f"/v1/appStoreVersionLocalizations/{localization}/{sets}?include={kind}")
        mine = [s for s in have["data"] if s["attributes"][attribute] == type_]
        id = mine[0]["id"] if mine else new(sets, {attribute: type_}, appStoreVersionLocalization=ref("appStoreVersionLocalizations", localization))["id"]
        there = {i["attributes"]["sourceFileChecksum"] for i in have.get("included", [])}
        if there == {hashlib.md5(f.read_bytes()).hexdigest() for f in files}:
            print(name, "are there already"); continue
        for old in have.get("included", []): ask("DELETE", f"/v1/{kind}/{old['id']}")
        order = [upload(kind, sets, id, f, **more) for f in files]
        ask("PATCH", f"/v1/{sets}/{id}/relationships/{kind}", {"data": [ref(kind, i) for i in order]})


def main():
    app = ask("GET", f"/v1/apps?filter[bundleId]={BUNDLE}")["data"][0]["id"]
    versions = ask("GET", f"/v1/apps/{app}/appStoreVersions?filter[platform]=MAC_OS")["data"]
    open_ = [v for v in versions if v["attributes"]["appVersionState"] in ("PREPARE_FOR_SUBMISSION", "REJECTED", "METADATA_REJECTED", "DEVELOPER_REJECTED", "INVALID_BINARY")]
    attributes = {"versionString": VERSION, "copyright": TEXT["copyright"], "releaseType": "AFTER_APPROVAL"}
    if open_:
        version = open_[0]["id"]; change("appStoreVersions", version, attributes)
    else:
        version = new("appStoreVersions", {"platform": "MAC_OS", **attributes}, app=ref("apps", app))["id"]
    localization = ask("GET", f"/v1/appStoreVersions/{version}/appStoreVersionLocalizations")["data"][0]["id"]
    texts = only(["description", "keywords", "promotionalText", "supportUrl", "marketingUrl"])
    if len(versions) > 1: texts["whatsNew"] = TEXT["whatsNew"]
    change("appStoreVersionLocalizations", localization, texts)

    info = [i for i in ask("GET", f"/v1/apps/{app}/appInfos")["data"] if i["attributes"]["state"] != "READY_FOR_DISTRIBUTION"][0]["id"]
    change("appInfos", info, primaryCategory=ref("appCategories", "MUSIC"))
    change("appInfoLocalizations", ask("GET", f"/v1/appInfos/{info}/appInfoLocalizations")["data"][0]["id"], only(["name", "subtitle", "privacyPolicyUrl"]))
    rating = ask("GET", f"/v1/appInfos/{info}/ageRatingDeclaration")["data"]
    yes_or_no = "gambling unrestrictedWebAccess lootBox advertising ageAssurance healthOrWellnessTopics messagingAndChat parentalControls userGeneratedContent socialMedia".split()
    how_much = """alcoholTobaccoOrDrugUseOrReferences contests gamblingSimulated gunsOrOtherWeapons horrorOrFearThemes matureOrSuggestiveThemes
        medicalOrTreatmentInformation profanityOrCrudeHumor sexualContentGraphicAndNudity sexualContentOrNudity violenceCartoonOrFantasy
        violenceRealistic violenceRealisticProlongedGraphicOrSadistic""".split()
    change("ageRatingDeclarations", rating["id"], {**{k: False for k in yes_or_no}, **{k: "NONE" for k in how_much}})
    change("apps", app, {"contentRightsDeclaration": "DOES_NOT_USE_THIRD_PARTY_CONTENT"})

    # Free, nearly everywhere
    code, prices = call("GET", f"/v1/apps/{app}/appPriceSchedule?include=manualPrices")
    if code != 200 or not prices.get("included"):
        points = ask("GET", f"/v1/apps/{app}/appPricePoints?filter[territory]=USA&limit=50")["data"]
        free = next(p["id"] for p in points if float(p["attributes"]["customerPrice"]) == 0)
        price = {"type": "appPrices", "id": "${free}", "attributes": {"startDate": None}, "relationships": {"appPricePoint": {"data": ref("appPricePoints", free)}}}
        new("appPriceSchedules", included=[price], app=ref("apps", app), baseTerritory=ref("territories", "USA"), manualPrices=[ref("appPrices", "${free}")])
        print("free")
    code, sold = call("GET", f"/v1/apps/{app}/appAvailabilityV2")
    if code != 200:
        lands = [t["id"] for t in ask("GET", "/v1/territories?limit=200")["data"]]
        places = [{"type": "territoryAvailabilities", "id": "${" + t + "}", "attributes": {"available": t not in WITHOUT}, "relationships": {"territory": {"data": ref("territories", t)}}} for t in lands]
        new("appAvailabilities", {"availableInNewTerritories": True}, version="v2", included=places, app=ref("apps", app), territoryAvailabilities=[ref("territoryAvailabilities", p["id"]) for p in places])
    else:
        there = ask("GET", f"/v2/appAvailabilities/{sold['data']['id']}/territoryAvailabilities?include=territory&limit=200")["data"]
        for place in there:
            wanted = place["relationships"]["territory"]["data"]["id"] not in WITHOUT
            if place["attributes"]["available"] != wanted: change("territoryAvailabilities", place["id"], {"available": wanted})

    # The contact that Apple's reviewers already have for the other app
    contacts = ask("GET", f"/v1/apps/{OTHER_APP}/appStoreVersions?include=appStoreReviewDetail&limit=3").get("included", [])
    contact = {k: contacts[0]["attributes"][k] for k in ("contactFirstName", "contactLastName", "contactPhone", "contactEmail")}
    review = {**contact, "demoAccountRequired": False, "notes": TEXT["reviewNotes"]}
    code, detail = call("GET", f"/v1/appStoreVersions/{version}/appStoreReviewDetail")
    if code == 200 and detail.get("data"): change("appStoreReviewDetails", detail["data"]["id"], review)
    else: new("appStoreReviewDetails", review, appStoreVersion=ref("appStoreVersions", version))
    media(localization)

    build = (MEDIA / "build").read_text().strip()
    print("waiting for Apple to unpack the build", build)
    for _ in range(80):
        builds = ask("GET", f"/v1/builds?filter[app]={app}&filter[version]={build}&limit=1")["data"]
        state = builds[0]["attributes"]["processingState"] if builds else "not there yet"
        if state in ("VALID", "INVALID", "FAILED"): break
        time.sleep(15)
    if state != "VALID": sys.exit(f"the build: {state}")
    ask("PATCH", f"/v1/appStoreVersions/{version}/relationships/build", {"data": ref("builds", builds[0]["id"])})
    print(VERSION, "build", builds[0]["attributes"]["version"], "is on the page")

    if "submit" in sys.argv:
        mine = ask("GET", f"/v1/reviewSubmissions?filter[app]={app}&filter[platform]=MAC_OS&filter[state]=READY_FOR_REVIEW")["data"]
        to = mine[0]["id"] if mine else new("reviewSubmissions", {"platform": "MAC_OS"}, app=ref("apps", app))["id"]
        if not ask("GET", f"/v1/reviewSubmissions/{to}/items")["data"]:
            new("reviewSubmissionItems", reviewSubmission=ref("reviewSubmissions", to), appStoreVersion=ref("appStoreVersions", version))
        print(change("reviewSubmissions", to, {"submitted": True})["data"]["attributes"]["state"])


main()
