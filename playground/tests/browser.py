"""Playground regressions against a served site, each in a fresh browser context."""

import base64
import json
import os
import re
import unittest
import zlib

from playwright.sync_api import expect, sync_playwright


URL = os.environ.get("PLAYGROUND_URL", "http://127.0.0.1:8000/playground/")


def unpack_link(link):
    packed = link.split("#run=1.")[1]
    return json.loads(zlib.decompress(base64.urlsafe_b64decode(packed + "==="), -15))


def run_link(shared):
    compressor = zlib.compressobj(wbits=-15)
    payload = compressor.compress(json.dumps(shared).encode()) + compressor.flush()
    return URL + "#run=1." + base64.urlsafe_b64encode(payload).decode().rstrip("=")


class Playground(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        playwright = sync_playwright().start()
        cls.addClassCleanup(playwright.stop)
        cls.browser = playwright.chromium.launch()
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        self.page = self.browser.new_page()
        self.addCleanup(self.page.close)
        self.page.goto(URL + "#scenario/quiet")
        expect(self.page.locator("#tab-watch")).to_be_visible()

    def menu(self, entry):
        self.page.get_by_role("button", name="Menu", exact=True).click()
        self.page.locator("#menu").get_by_text(entry, exact=True).click()

    def finish_e3(self):
        self.page.locator("#run-e3").click()
        expect(self.page.locator("#panel")).to_contain_text("published the plaintext")

    def request_another_e3(self):
        self.page.get_by_role("button", name="+ E3", exact=True).click()
        self.menu("Run to…")
        self.page.get_by_role("button", name="has its next chain fact").click()
        expect(self.page.get_by_label("Focused E3")).to_have_value("2")

    def share_link(self):
        self.menu("Save or share")
        link = self.page.locator("#share-link")
        expect(link).to_have_value(re.compile(r"#run=1\."))
        # A native link names the default port. Open it on this test server.
        return URL + "#" + link.input_value().split("#", 1)[1]

    def replay_moves(self, moves):
        shared = unpack_link(self.share_link())
        shared["recipe"]["moves"] = moves
        self.page.goto(run_link(shared))
        expect(self.page).to_have_url(URL)

    def test_navbar_keeps_playback_and_menu_in_reach(self):
        bar = self.page.get_by_role("banner")
        menu = self.page.get_by_role("navigation", name="Playground menu")
        clock = self.page.locator("#heads").get_by_role("timer", name="Virtual time")
        expect(self.page.get_by_role("contentinfo")).to_have_count(0)
        expect(bar.get_by_role("button")).to_have_text(["Step", "Play", "Run E3", "Menu"])
        expect(bar).not_to_contain_text("0 s", use_inner_text=True)
        for width in (1280, 320):
            with self.subTest(width=width):
                self.page.set_viewport_size({"width": width, "height": 720})
                for control in ("step", "play", "run-e3", "menu-button"):
                    expect(bar.locator(f"#{control}")).to_be_in_viewport(ratio=1)
                bar.locator("#menu-button").click()
                expect(menu).to_be_in_viewport(ratio=1)
                self.assertGreaterEqual(menu.bounding_box()["y"], bar.bounding_box()["height"] - 1)
                self.page.keyboard.press("Escape")
                self.page.locator("#band .chip.next").click()
                expect(self.page.locator(".action-bar")).to_contain_text("RequestE3")
                expect(clock).to_have_text("0 s")
        bar.locator("#step").click()
        expect(clock).to_have_text("1 s")
        play = bar.locator("#play")
        position = play.bounding_box()
        play.click()
        expect(play).to_have_text("Pause")
        self.assertEqual(play.bounding_box(), position)
        play.click()
        expect(play).to_have_text("Play")

    def test_quick_steps_report_the_offline_reader_each_one_reached(self):
        moves = [{"op": "down", "operator": i} for i in (1, 2, 3)]
        self.replay_moves(moves + [{"op": "steps", "count": 1}])
        step = self.page.locator("#step")
        self.page.locator("#tab-flight").click()
        expect(self.page.locator(".action-bar")).to_contain_text("op 1")
        step.click()
        expect(self.page.locator("#toast")).to_contain_text("op 1")
        # Both clicks arrive before either queued command gets its reply.
        step.evaluate("(button) => { button.click(); button.click(); }")
        expect(self.page.locator(".action-bar")).to_contain_text("op 4")
        expect(self.page.locator("#toast")).to_contain_text(
            re.compile(r"op 3 .*reader offline\. No entry was journaled")
        )
        expect(self.page.locator("#toast")).to_be_in_viewport(ratio=1)

    def test_help_keeps_focus_off_playback_and_returns_to_menu(self):
        self.menu("Help & tour")
        tour = self.page.locator("#help-tour")
        expect(tour).to_be_focused()
        self.page.keyboard.press("Shift+Tab")
        expect(self.page.locator("#help-close")).to_be_focused()
        self.page.keyboard.press("ArrowRight")
        self.page.keyboard.press("Enter")
        expect(self.page.locator("#help")).to_be_hidden()
        expect(self.page.locator("#menu-button")).to_be_focused()
        expect(self.page.locator("#band .chip.next")).to_contain_text("RequestE3")
        self.page.keyboard.press("?")
        self.page.keyboard.press("Tab")
        self.page.keyboard.press("Tab")
        expect(tour).to_be_focused()
        self.page.keyboard.press("Escape")
        expect(self.page.locator("#menu-button")).to_be_focused()

    def test_run_e3_that_stops_short_keeps_the_inspected_step(self):
        self.replay_moves([{"op": "down", "operator": 2}, {"op": "steps", "count": 1}])
        self.page.get_by_role("button", name="RequestE3 · the chain at 1 s", exact=True).click()
        self.page.locator("#run-e3").click()
        expect(self.page.locator("#toast")).to_contain_text("without getting there")
        expect(self.page.locator("#panel h2")).to_have_text("RequestE3")
        expect(self.page.locator("#tab-step")).to_have_attribute("aria-selected", "true")

    def test_run_e3_shows_its_own_result_after_replaying_two_queued_requests(self):
        self.replay_moves([{"op": "request", "terms": {}}])
        expect(self.page.locator("#run-e3")).to_have_attribute("title", re.compile("Run E3 1 "))
        self.finish_e3()
        expect(self.page.get_by_label("Focused E3")).to_have_value("1")
        expect(self.page.locator("#panel h2")).to_contain_text("E3 1")

    def test_more_deliveries_focuses_the_first_added_row_even_on_the_last_page(self):
        self.replay_moves([{"op": "request", "terms": {}}] * 204)
        self.page.locator("#tab-flight").click()
        self.page.locator("#panel summary").filter(has_text="All queued deliveries").click()
        rows = self.page.locator("#queue-list .flight-row")
        more = self.page.get_by_role("button", name="Show more deliveries")
        expect(rows).to_have_count(100)
        for before, after in ((100, 200), (200, 205)):
            more.press("Enter")
            expect(rows).to_have_count(after)
            expect(rows.nth(before)).to_be_focused()
        expect(more).to_have_count(0)
        self.page.keyboard.press("Enter")
        expect(self.page.locator(".action-bar")).to_contain_text("E3 201")

    def test_next_fact_is_unavailable_for_the_finished_e3(self):
        self.finish_e3()
        self.request_another_e3()
        picker = self.page.get_by_label("Focused E3")
        picker.select_option("1")
        self.menu("Run to…")
        expect(self.page.get_by_role("button", name="has its next chain fact")).to_be_disabled()
        self.page.keyboard.press("Escape")
        picker.select_option("2")
        expect(self.page.locator("#panel")).to_contain_text("Operators submit tickets")

    def test_share_keeps_keyboard_activation_off_the_board(self):
        self.share_link()
        name = self.page.get_by_label("A name for this run")
        expect(name).to_be_focused()
        self.page.keyboard.press("Shift+Tab")
        expect(self.page.locator("#share-close")).to_be_focused()
        self.page.keyboard.press("ArrowRight")
        self.page.keyboard.press("Tab")
        expect(name).to_be_focused()
        name.fill("Before the first delivery")
        self.page.keyboard.press("Enter")
        expect(self.page.locator("#saved-list")).to_contain_text("Before the first delivery")
        expect(self.page.locator("#share #toast")).to_be_in_viewport(ratio=1)
        expect(self.page.locator("#band .chip.next")).to_contain_text("RequestE3")
        self.page.keyboard.press("Escape")
        expect(self.page.locator("#share")).to_be_hidden()
        expect(self.page.locator("#menu-button")).to_be_focused()

    def test_queue_update_preserves_the_delay_and_focus(self):
        self.page.locator("#step").click()
        self.page.locator("#band .chip").filter(has_text="FulfillRandomness").click()
        self.page.locator("#panel summary").filter(has_text="Delivery details").click()
        duration = self.page.get_by_label("Delay duration")
        duration.select_option("3600")
        duration.focus()
        # A playback delivery without moving keyboard focus to Step.
        self.page.locator("#step").dispatch_event("click")
        expect(self.page.locator("#queue-next button")).to_contain_text("op 2")
        expect(duration).to_have_value("3600")
        expect(duration).to_be_focused()
        self.page.get_by_role("button", name="Delay by").click()
        expect(self.page.locator(".action-bar")).to_contain_text("3,605 s")

    def test_shared_link_reopens_the_inspected_proof(self):
        self.finish_e3()
        self.request_another_e3()  # Keep E3 2 in focus while inspecting E3 1's proof.
        label = self.page.get_by_role("button", name="SharesMade · op 4 at 107 s", exact=True)
        row = self.page.locator(".row").filter(has=label)
        row.get_by_role("button", name="Show proofs and effects for SharesMade · op 4").click()
        proof = "C3a · op 3 · encrypt secret row 1"
        self.page.get_by_role("button", name=proof, exact=True).click()
        self.page.keyboard.press("Tab")  # Moving through the fields leaves the proof open.
        link = self.share_link()
        recipient = self.browser.new_page()
        self.addCleanup(recipient.close)
        recipient.goto(link)
        opened = recipient.locator("#panel details[open] > summary").filter(has_text=proof)
        expect(opened).to_be_focused()
        expect(recipient.get_by_role("button", name=proof, exact=True)).to_be_visible()
        expect(recipient.get_by_text("Proof blob", exact=True)).to_be_visible()
        expect(recipient.locator("#panel .when")).to_contain_text("E3 1")
        recipient.locator("#tab-e3").click()
        expect(recipient.get_by_label("Focused E3")).to_have_value("2")

    def test_event_links_open_without_a_valid_proof_target(self):
        self.finish_e3()
        self.page.get_by_role("button", name="SharesMade · op 4 at 107 s", exact=True).click()
        link = self.share_link()
        shared = unpack_link(link)
        self.assertNotIn("proof", shared["view"])
        for proof in (None, -1, 15, "0"):
            with self.subTest(proof=proof):
                if proof is not None:
                    shared["view"]["proof"] = proof
                    link = run_link(shared)
                self.page.goto(link)
                expect(self.page).to_have_url(URL)
                expect(self.page.locator("#panel h2")).to_have_text("SharesMade")
                expect(self.page.locator("#panel details[open]")).to_have_count(0)

    def test_proof_selected_in_the_inspector_unfolds_its_board_row_on_replay(self):
        self.finish_e3()
        self.page.get_by_role("button", name="SharesMade · op 4 at 107 s", exact=True).click()
        summaries = self.page.locator("#panel summary")
        summaries.filter(has_text="Step details").click()
        summaries.filter(has_text="Proof outputs").click()
        # Two proofs are open; the most recently inspected one is at index zero.
        summaries.filter(has_text="C2a · compute secret shares").click()
        proof = "C1 · make the share of the public key"
        summaries.filter(has_text=proof).click()
        self.page.goto(self.share_link())
        expect(self.page).to_have_url(URL)
        expect(summaries.filter(has_text=proof)).to_be_focused()
        expect(self.page.get_by_role("button", name=proof, exact=True)).to_be_visible()
        expect(self.page.get_by_text("Signing hash 1", exact=True)).to_be_visible()


if __name__ == "__main__":
    unittest.main()
