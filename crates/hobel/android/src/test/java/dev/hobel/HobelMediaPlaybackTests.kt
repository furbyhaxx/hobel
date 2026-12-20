package dev.hobel

import org.junit.Assert.*
import org.junit.Test

class HobelMediaPlaybackTests {
    private class FakeClock(var nowMs: Long = 10_000L) {
        fun advance(deltaMs: Long) {
            nowMs += deltaMs
        }
    }

    private data class RecordedPlayback(
        val status: Int,
        val positionMs: Long,
        val speed: Float,
        val updateTimeMs: Long,
    ) {
        fun extrapolatedAt(nowMs: Long): Long {
            if (status != HobelPlaybackAnchor.STATUS_PLAYING) return positionMs
            val deltaMs = (nowMs - updateTimeMs).coerceAtLeast(0L)
            return positionMs + (deltaMs.toDouble() * speed.toDouble()).toLong()
        }
    }

    private class FakeMediaHost {
        var appliedMetadata: HobelMediaMetadata<String>? = null
        var appliedPlayback: RecordedPlayback? = null
        var playbackUpdates = 0
        var metadataUpdates = 0
        var notificationUpdates = 0
        var inForeground = false
        private var tracker = HobelMediaSyncTracker()

        fun sync(state: HobelMediaState<String>) {
            val snap = state.snapshot()
            val plan = tracker.plan(snap, inForeground)
            if (plan.updateMetadata) {
                appliedMetadata = snap.metadata
                metadataUpdates++
            }
            if (plan.updatePlaybackState) {
                appliedPlayback = RecordedPlayback(
                    status = snap.playback.status,
                    positionMs = snap.playback.positionMs,
                    speed = snap.playback.playbackSpeed(),
                    updateTimeMs = snap.playback.updateTimeMs,
                )
                playbackUpdates++
            }
            if (plan.updateNotification) {
                notificationUpdates++
                inForeground = snap.playback.status == HobelPlaybackAnchor.STATUS_PLAYING
            }
            tracker.markApplied(snap)
        }

        fun recreateService(state: HobelMediaState<String>) {
            inForeground = false
            tracker = HobelMediaSyncTracker()
            sync(state)
        }
    }

    @Test fun metadataSkipAndRecreationPreserveClockAcrossRates() {
        val cases = listOf(
            0.5f to 34_000L,
            1.0f to 38_000L,
            1.5f to 42_000L,
        )
        for ((rate, expectedAt8s) in cases) {
            val clock = FakeClock(10_000L)
            val state = HobelMediaState<String> { clock.nowMs }
            val host = FakeMediaHost()

            val t0 = state.beginMetadataUpdate()
            assertTrue(state.commitMetadata(t0, "Chapter 1", "Author", "Book", 600_000L, null))
            state.setPlayback(HobelPlaybackAnchor.STATUS_PLAYING, 30_000L, rate)
            host.sync(state)
            assertEquals(1, host.playbackUpdates)
            assertEquals(1, host.metadataUpdates)
            assertEquals(30_000L, host.appliedPlayback!!.extrapolatedAt(clock.nowMs))

            clock.advance(8_000L)
            assertEquals(expectedAt8s, host.appliedPlayback!!.extrapolatedAt(clock.nowMs))

            // Artwork-only update must not touch PlaybackState or reset updateTimeMs.
            val tArt = state.beginMetadataUpdate()
            assertTrue(state.commitMetadata(tArt, "Chapter 1", "Author", "Book", 600_000L, "cover-v1"))
            host.sync(state)
            assertEquals(1, host.playbackUpdates)
            assertEquals(2, host.metadataUpdates)
            assertEquals(2, host.notificationUpdates)
            assertEquals("cover-v1", host.appliedMetadata!!.artwork)
            assertEquals(10_000L, host.appliedPlayback!!.updateTimeMs)
            assertEquals(expectedAt8s, host.appliedPlayback!!.extrapolatedAt(clock.nowMs))

            // Skip interval change updates notification only and keeps clock anchor.
            assertTrue(state.setSkipIntervals(10.0, 45.0))
            host.sync(state)
            assertEquals(1, host.playbackUpdates)
            assertEquals(2, host.metadataUpdates)
            assertEquals(3, host.notificationUpdates)
            assertEquals(expectedAt8s, host.appliedPlayback!!.extrapolatedAt(clock.nowMs))

            // Chapter title change keeps clock anchor.
            val tChapter = state.beginMetadataUpdate()
            assertTrue(state.commitMetadata(tChapter, "Chapter 2", "Author", "Book", 600_000L, "cover-v1"))
            host.sync(state)
            assertEquals(1, host.playbackUpdates)
            assertEquals(3, host.metadataUpdates)
            assertEquals(4, host.notificationUpdates)
            assertEquals("Chapter 2", host.appliedMetadata!!.title)
            assertEquals(expectedAt8s, host.appliedPlayback!!.extrapolatedAt(clock.nowMs))

            // Service recreation re-publishes PlaybackState using the original updateTimeMs.
            host.recreateService(state)
            assertEquals(2, host.playbackUpdates)
            assertEquals(10_000L, host.appliedPlayback!!.updateTimeMs)
            assertEquals(30_000L, host.appliedPlayback!!.positionMs)
            assertEquals(expectedAt8s, host.appliedPlayback!!.extrapolatedAt(clock.nowMs))
        }
    }

    @Test fun delayedMainThreadApplyUsesPublishTimestamp() {
        val clock = FakeClock(10_000L)
        val state = HobelMediaState<String> { clock.nowMs }
        val host = FakeMediaHost()

        state.setPlayback(HobelPlaybackAnchor.STATUS_PLAYING, 30_000L, 1.5f)
        // Simulate main-thread work delaying applyCurrentState by 600 ms.
        clock.advance(600L)
        host.sync(state)

        assertEquals(10_000L, host.appliedPlayback!!.updateTimeMs)
        assertEquals(30_900L, host.appliedPlayback!!.extrapolatedAt(clock.nowMs))
        clock.advance(7_400L)
        assertEquals(42_000L, host.appliedPlayback!!.extrapolatedAt(clock.nowMs))
    }

    @Test fun pausedAndStoppedStatesKeepPositionFrozenWhileUpdatingMetadata() {
        val clock = FakeClock(10_000L)
        val state = HobelMediaState<String> { clock.nowMs }
        val host = FakeMediaHost()

        val t0 = state.beginMetadataUpdate()
        state.commitMetadata(t0, "Chapter 1", "Author", "Book", 600_000L, null)
        state.setPlayback(HobelPlaybackAnchor.STATUS_PAUSED, 42_000L, 1.5f)
        host.sync(state)
        assertEquals(0f, host.appliedPlayback!!.speed, 0f)
        assertEquals(42_000L, host.appliedPlayback!!.extrapolatedAt(clock.nowMs))

        clock.advance(15_000L)
        val tArt = state.beginMetadataUpdate()
        state.commitMetadata(tArt, "Chapter 1 (Art)", "Author", "Book", 600_000L, "paused-art")
        host.sync(state)
        assertEquals(1, host.playbackUpdates)
        assertEquals(2, host.metadataUpdates)
        assertEquals(2, host.notificationUpdates)
        assertEquals("paused-art", host.appliedMetadata!!.artwork)
        assertEquals("Chapter 1 (Art)", host.appliedMetadata!!.title)
        assertEquals(42_000L, host.appliedPlayback!!.extrapolatedAt(clock.nowMs))

        // Playing then stopSession freezes position at the extrapolated stop time.
        state.setPlayback(HobelPlaybackAnchor.STATUS_PLAYING, 30_000L, 1.5f)
        host.sync(state)
        clock.advance(8_000L)
        state.stopSession()
        host.sync(state)
        assertEquals(HobelPlaybackAnchor.STATUS_STOPPED, host.appliedPlayback!!.status)
        assertEquals(0f, host.appliedPlayback!!.speed, 0f)
        assertEquals(42_000L, host.appliedPlayback!!.positionMs)

        clock.advance(20_000L)
        val tStoppedMeta = state.beginMetadataUpdate()
        state.commitMetadata(tStoppedMeta, "Stopped Title", null, null, 600_000L, null)
        host.sync(state)
        assertEquals(42_000L, host.appliedPlayback!!.extrapolatedAt(clock.nowMs))
    }

    @Test fun backwardSeekImmediatelyBeforeDelayedArtReplyWins() {
        val clock = FakeClock(10_000L)
        val state = HobelMediaState<String> { clock.nowMs }
        val host = FakeMediaHost()

        state.setPlayback(HobelPlaybackAnchor.STATUS_PLAYING, 30_000L, 1.5f)
        host.sync(state)

        // Art decode starts before the seek and finishes after the seek.
        clock.advance(7_500L)
        val staleArtTicket = state.beginMetadataUpdate()

        // Explicit backward seek back to 30_000 ms (same raw position, new anchor time).
        clock.advance(500L) // now = 18_000 ms
        state.setPlayback(HobelPlaybackAnchor.STATUS_PLAYING, 30_000L, 1.5f)

        // Delayed art reply arrives after the seek, before/around sync.
        clock.advance(200L) // now = 18_200 ms
        assertTrue(state.commitMetadata(staleArtTicket, "Chapter 1", "Author", "Book", 600_000L, "delayed-art"))
        host.sync(state)

        assertEquals(2, host.playbackUpdates)
        assertEquals(18_000L, host.appliedPlayback!!.updateTimeMs)
        assertEquals(30_000L, host.appliedPlayback!!.positionMs)
        assertEquals(30_300L, host.appliedPlayback!!.extrapolatedAt(clock.nowMs))
        assertEquals("delayed-art", host.appliedMetadata!!.artwork)

        // Out-of-order older metadata decode cannot clobber a newer metadata update.
        val olderTicket = state.beginMetadataUpdate()
        val newerTicket = state.beginMetadataUpdate()
        assertTrue(state.commitMetadata(newerTicket, "Chapter 2", "Author", "Book", 600_000L, "art-2"))
        assertFalse(state.commitMetadata(olderTicket, "Chapter 1", "Author", "Book", 600_000L, "art-1"))
        host.sync(state)
        assertEquals("Chapter 2", host.appliedMetadata!!.title)
        assertEquals("art-2", host.appliedMetadata!!.artwork)
    }

    @Test fun switchingToShorterDurationItemKeepsMetadataAndClockAligned() {
        val clock = FakeClock(10_000L)
        val state = HobelMediaState<String> { clock.nowMs }
        val host = FakeMediaHost()

        val t1 = state.beginMetadataUpdate()
        state.commitMetadata(t1, "Long Book", "Author", "Series", 600_000L, "art-long")
        state.setPlayback(HobelPlaybackAnchor.STATUS_PLAYING, 400_000L, 1.0f)
        host.sync(state)

        clock.advance(5_000L) // 15_000 ms
        state.setPlayback(HobelPlaybackAnchor.STATUS_PLAYING, 0L, 1.0f)
        host.sync(state)

        clock.advance(3_000L) // 18_000 ms
        val t2 = state.beginMetadataUpdate()
        state.commitMetadata(t2, "Short Track", "Author", "Series", 120_000L, "art-short")
        host.sync(state)

        assertEquals(120_000L, host.appliedMetadata!!.durationMs)
        assertEquals("Short Track", host.appliedMetadata!!.title)
        assertEquals(15_000L, host.appliedPlayback!!.updateTimeMs)
        assertEquals(0L, host.appliedPlayback!!.positionMs)
        assertEquals(3_000L, host.appliedPlayback!!.extrapolatedAt(clock.nowMs))
    }
}
