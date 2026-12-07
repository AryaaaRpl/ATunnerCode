import Foundation

@main
struct ScreenTimeEngineTestRunner {
    static func expect(_ condition: Bool, _ msg: String) {
        if !condition {
            fputs("FAIL: \(msg)\n", stderr)
            exit(1)
        }
    }

    static func makeTempURL() -> (URL, URL) {
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("ATunnerCode_ScreenTimeTests_\(UUID().uuidString)")
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return (dir, dir.appendingPathComponent("screentime.json"))
    }

    static func waitUntil(timeout: TimeInterval = 2.0, _ predicate: () -> Bool) -> Bool {
        let deadline = Date().addingTimeInterval(timeout)
        while Date() < deadline {
            if predicate() { return true }
            Thread.sleep(forTimeInterval: 0.01)
        }
        return predicate()
    }

    static func main() {
        test1_NoDiskWriteBeforeFlushInterval()
        test2_SuccessfulWriteAdvancesPersistedGeneration()
        test3_FailedWritePreservesDirtyState()
        test4_FailedWriteRetriesWithoutNewSampleMutation()
        test5_MutationDuringInFlightWriteRemainsDirty()
        test6_SerialFifoOrderingPreservesLatestSnapshot()
        test7_NormalStopFlushesLatestDirtySnapshot()
        test8_ShutdownTimeoutDoesNotFalselyMarkPersisted()
        test9_DayRolloverPersistsArchivedAndCurrentDayState()
        print("ALL 9 ScreenTimeEngineTests PASSED")
    }

    // 1. No disk write before the configured flush interval
    static func test1_NoDiskWriteBeforeFlushInterval() {
        let (dir, url) = makeTempURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        var now: TimeInterval = 100.0
        var writeCount = 0
        let lock = NSLock()

        let engine = ScreenTimeEngine(
            storageURL: url,
            flushInterval: 45.0,
            uptimeProvider: { now },
            idleSecondsProvider: { 0 },
            frontmostAppProvider: { ("Xcode", "com.apple.dt.Xcode") },
            dataWriter: { _, _ in
                lock.lock(); writeCount += 1; lock.unlock()
                return true
            }
        )

        engine.sampleTick()
        now = 120.0
        engine.sampleTick()
        now = 144.0
        engine.sampleTick()
        Thread.sleep(forTimeInterval: 0.05)

        lock.lock(); let countBefore = writeCount; lock.unlock()
        expect(countBefore == 0, "Expected 0 writes before 45s interval, got \(countBefore)")
        expect(engine.isDirty, "Engine must be dirty before flush")
        print("PASS: test1_NoDiskWriteBeforeFlushInterval")
    }

    // 2. Successful write advances persisted generation
    static func test2_SuccessfulWriteAdvancesPersistedGeneration() {
        let (dir, url) = makeTempURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        var now: TimeInterval = 100.0
        let engine = ScreenTimeEngine(
            storageURL: url,
            flushInterval: 45.0,
            uptimeProvider: { now },
            idleSecondsProvider: { 0 },
            frontmostAppProvider: { ("Xcode", "com.apple.dt.Xcode") }
        )

        engine.sampleTick()
        expect(engine.currentSnapshotGeneration == 1 && engine.persistedSnapshotGeneration == 0, "Generation must be 1/0 before flush")

        now = 146.0
        engine.sampleTick()
        expect(waitUntil { !engine.isDirty }, "Successful write must clear dirty state")
        expect(engine.currentSnapshotGeneration == 2 && engine.persistedSnapshotGeneration == 2, "Persisted generation must advance to 2")

        // Verify JSON schema compatibility
        let data = try? Data(contentsOf: url)
        let decoded = data.flatMap { try? JSONDecoder().decode([DailyScreenTime].self, from: $0) }
        expect(decoded?.count == 1 && decoded?.first?.apps["Xcode"]?.seconds == 10, "Serialized JSON must decode with expected schema")
        print("PASS: test2_SuccessfulWriteAdvancesPersistedGeneration")
    }

    // 3. Failed write preserves dirty state
    static func test3_FailedWritePreservesDirtyState() {
        let (dir, url) = makeTempURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        var now: TimeInterval = 100.0
        var writeAttempts = 0
        let lock = NSLock()

        let engine = ScreenTimeEngine(
            storageURL: url,
            flushInterval: 45.0,
            uptimeProvider: { now },
            idleSecondsProvider: { 0 },
            frontmostAppProvider: { ("Terminal", "com.apple.Terminal") },
            dataWriter: { _, _ in
                lock.lock(); writeAttempts += 1; lock.unlock()
                return false
            }
        )

        engine.sampleTick()
        now = 146.0
        engine.sampleTick()
        expect(waitUntil { lock.lock(); let c = writeAttempts; lock.unlock(); return c == 1 }, "Write must be attempted")
        Thread.sleep(forTimeInterval: 0.05)

        expect(engine.isDirty, "Failed write must preserve dirty state")
        expect(engine.persistedSnapshotGeneration == 0, "Failed write must not advance persistedGeneration")
        print("PASS: test3_FailedWritePreservesDirtyState")
    }

    // 4. Failed write retries without requiring a new sample mutation
    static func test4_FailedWriteRetriesWithoutNewSampleMutation() {
        let (dir, url) = makeTempURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        var now: TimeInterval = 100.0
        var allowWrite = false
        var attempts = 0
        let lock = NSLock()

        let engine = ScreenTimeEngine(
            storageURL: url,
            flushInterval: 45.0,
            uptimeProvider: { now },
            idleSecondsProvider: { 0 },
            frontmostAppProvider: { ("Safari", "com.apple.Safari") },
            dataWriter: { data, target in
                lock.lock()
                attempts += 1
                let ok = allowWrite
                lock.unlock()
                if ok {
                    try? data.write(to: target, options: .atomic)
                }
                return ok
            }
        )

        engine.sampleTick()
        now = 146.0
        engine.flushIfNeeded()
        expect(waitUntil { lock.lock(); let a = attempts; lock.unlock(); return a == 1 }, "First flush attempt must run")
        expect(engine.isDirty, "Dirty state must remain after failure")

        // Allow writes and advance time without calling sampleTick()
        lock.lock(); allowWrite = true; lock.unlock()
        now = 192.0
        engine.flushIfNeeded()
        expect(waitUntil { !engine.isDirty }, "Retry flush must succeed without a new sample mutation")
        lock.lock(); let totalAttempts = attempts; lock.unlock()
        expect(totalAttempts == 2, "Expected 2 write attempts, got \(totalAttempts)")
        print("PASS: test4_FailedWriteRetriesWithoutNewSampleMutation")
    }

    // 5. Mutation during an in-flight write remains dirty
    static func test5_MutationDuringInFlightWriteRemainsDirty() {
        let (dir, url) = makeTempURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        var now: TimeInterval = 100.0
        let writeStarted = DispatchSemaphore(value: 0)
        let writeRelease = DispatchSemaphore(value: 0)
        var writeCount = 0
        let lock = NSLock()

        let engine = ScreenTimeEngine(
            storageURL: url,
            flushInterval: 45.0,
            uptimeProvider: { now },
            idleSecondsProvider: { 0 },
            frontmostAppProvider: { ("Code", "com.microsoft.VSCode") },
            dataWriter: { data, target in
                lock.lock(); writeCount += 1; let n = writeCount; lock.unlock()
                if n == 1 {
                    writeStarted.signal()
                    _ = writeRelease.wait(timeout: .now() + 2.0)
                }
                try? data.write(to: target, options: .atomic)
                return true
            }
        )

        engine.sampleTick() // gen 1
        now = 146.0
        engine.flushIfNeeded() // starts writing gen 1
        expect(writeStarted.wait(timeout: .now() + 2.0) == .success, "Write 1 must be in flight")

        // Mutate while write 1 is in flight
        engine.sampleTick() // gen 2
        writeRelease.signal()

        expect(waitUntil { engine.persistedSnapshotGeneration == 1 }, "Write 1 must advance persistedGeneration to 1")
        expect(engine.currentSnapshotGeneration == 2, "Current generation must be 2")
        expect(engine.isDirty, "Engine must remain dirty after write 1 completes because gen 2 occurred in-flight")
        print("PASS: test5_MutationDuringInFlightWriteRemainsDirty")
    }

    // 6. Serial FIFO ordering preserves the latest snapshot
    static func test6_SerialFifoOrderingPreservesLatestSnapshot() {
        let (dir, url) = makeTempURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        var now: TimeInterval = 100.0
        let w1Started = DispatchSemaphore(value: 0)
        let w1Gate = DispatchSemaphore(value: 0)
        var writtenSeconds: [Int] = []
        let lock = NSLock()

        let engine = ScreenTimeEngine(
            storageURL: url,
            flushInterval: 10.0,
            uptimeProvider: { now },
            idleSecondsProvider: { 0 },
            frontmostAppProvider: { ("Xcode", "com.apple.dt.Xcode") },
            dataWriter: { data, target in
                let decoded = try? JSONDecoder().decode([DailyScreenTime].self, from: data)
                let secs = decoded?.first?.totalActiveSeconds ?? -1
                lock.lock(); let isFirst = writtenSeconds.isEmpty; lock.unlock()
                if isFirst {
                    w1Started.signal()
                    _ = w1Gate.wait(timeout: .now() + 2.0)
                }
                lock.lock(); writtenSeconds.append(secs); lock.unlock()
                try? data.write(to: target, options: .atomic)
                return true
            }
        )

        engine.sampleTick() // 5s
        now = 115.0
        engine.flushIfNeeded()
        expect(w1Started.wait(timeout: .now() + 2.0) == .success, "First write started")

        engine.sampleTick() // 10s
        engine.sampleTick() // 15s
        now = 130.0
        engine.flushIfNeeded() // queues 15s snapshot behind 5s snapshot

        w1Gate.signal()
        expect(waitUntil { !engine.isDirty }, "All queued writes must finish")
        lock.lock(); let order = writtenSeconds; lock.unlock()
        expect(order == [5, 15], "Serial FIFO must write [5, 15], got \(order)")

        let diskData = try? Data(contentsOf: url)
        let diskDecoded = diskData.flatMap { try? JSONDecoder().decode([DailyScreenTime].self, from: $0) }
        expect(diskDecoded?.first?.totalActiveSeconds == 15, "Disk must contain latest snapshot (15s)")
        print("PASS: test6_SerialFifoOrderingPreservesLatestSnapshot")
    }

    // 7. Normal stop flushes the latest dirty snapshot
    static func test7_NormalStopFlushesLatestDirtySnapshot() {
        let (dir, url) = makeTempURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        var now: TimeInterval = 100.0
        let engine = ScreenTimeEngine(
            storageURL: url,
            flushInterval: 45.0,
            shutdownFlushTimeout: 1.0,
            uptimeProvider: { now },
            idleSecondsProvider: { 0 },
            frontmostAppProvider: { ("Discord", "com.hnc.Discord") }
        )

        engine.sampleTick()
        now = 105.0
        engine.sampleTick()
        expect(engine.isDirty, "Must be dirty before stop")

        let flushed = engine.stopAndFlush()
        expect(flushed && !engine.isDirty, "Normal stop must flush dirty state cleanly")

        let data = try? Data(contentsOf: url)
        let decoded = data.flatMap { try? JSONDecoder().decode([DailyScreenTime].self, from: $0) }
        expect(decoded?.first?.apps["Discord"]?.seconds == 10, "Disk must have flushed 10s for Discord")
        print("PASS: test7_NormalStopFlushesLatestDirtySnapshot")
    }

    // 8. Shutdown timeout does not falsely mark persistence successful
    static func test8_ShutdownTimeoutDoesNotFalselyMarkPersisted() {
        let (dir, url) = makeTempURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        let gate = DispatchSemaphore(value: 0)
        defer { gate.signal() }

        let engine = ScreenTimeEngine(
            storageURL: url,
            flushInterval: 45.0,
            shutdownFlushTimeout: 0.05,
            idleSecondsProvider: { 0 },
            frontmostAppProvider: { ("Safari", "com.apple.Safari") },
            dataWriter: { _, _ in
                _ = gate.wait(timeout: .now() + 1.0)
                return false
            }
        )

        engine.sampleTick()
        expect(engine.isDirty, "Must be dirty before stop")

        let ok = engine.stopAndFlush(timeout: 0.05)
        expect(!ok, "Timed-out shutdown flush must return false")
        expect(engine.isDirty, "Timed-out shutdown flush must preserve dirty state")
        expect(engine.persistedSnapshotGeneration == 0, "persistedGeneration must remain 0 on timeout")
        print("PASS: test8_ShutdownTimeoutDoesNotFalselyMarkPersisted")
    }

    // 9. Day rollover persists the correct archived and current-day state
    static func test9_DayRolloverPersistsArchivedAndCurrentDayState() {
        let (dir, url) = makeTempURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        let day1 = Date(timeIntervalSince1970: 1_765_000_000)
        let day2 = day1.addingTimeInterval(86_400)
        var currentDate = day1

        let engine = ScreenTimeEngine(
            storageURL: url,
            flushInterval: 45.0,
            shutdownFlushTimeout: 1.0,
            dateProvider: { currentDate },
            idleSecondsProvider: { 0 },
            frontmostAppProvider: { ("Xcode", "com.apple.dt.Xcode") }
        )

        engine.sampleTick() // day 1: 5s
        currentDate = day2
        engine.sampleTick() // rolls over day 1 to history7Days, starts day 2: 5s, forces flush

        expect(waitUntil { !engine.isDirty }, "Day rollover must trigger flush")
        let data = try? Data(contentsOf: url)
        let decoded = data.flatMap { try? JSONDecoder().decode([DailyScreenTime].self, from: $0) }
        expect(decoded?.count == 2, "Expected 2 days persisted (archived + current), got \(decoded?.count ?? -1)")
        expect(decoded?[0].totalActiveSeconds == 5 && decoded?[1].totalActiveSeconds == 5, "Both days must record 5s")
        expect(decoded?[0].dateKey != decoded?[1].dateKey, "Archived and current dateKeys must differ")
        print("PASS: test9_DayRolloverPersistsArchivedAndCurrentDayState")
    }
}
