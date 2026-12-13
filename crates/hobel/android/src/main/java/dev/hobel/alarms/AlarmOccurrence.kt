package dev.hobel.alarms

internal sealed class Occurrence {
    data class Armed(val token: String, val due: Long) : Occurrence()
    data class Snoozed(val token: String, val due: Long) : Occurrence()
    data class Starting(val token: String, val due: Long, val deadline: Long) : Occurrence()
    data class Ringing(val token: String, val due: Long, val deadline: Long) : Occurrence()
    data class Finished(val token: String, val outcome: Outcome) : Occurrence()
}

internal enum class Outcome { DISMISSED, MISSED, FAILED }

internal sealed class OccurrenceEvent {
    data class Fire(val token: String, val elapsed: Long, val duration: Long) : OccurrenceEvent()
    data class Ready(val token: String, val elapsed: Long) : OccurrenceEvent()
    data class SnoozeCommitted(val token: String, val replacement: String, val due: Long) : OccurrenceEvent()
    data class Dismiss(val token: String) : OccurrenceEvent()
    data class Expire(val token: String, val elapsed: Long) : OccurrenceEvent()
    data class Fail(val token: String) : OccurrenceEvent()
}

internal enum class OccurrenceEffect { START, CHANGED, MISSED, FAILED }
internal data class OccurrenceStep(val state: Occurrence, val effects: List<OccurrenceEffect> = emptyList())

internal object AlarmOccurrence {
    fun step(state: Occurrence, event: OccurrenceEvent): OccurrenceStep {
        val token = when (state) {
            is Occurrence.Armed -> state.token
            is Occurrence.Snoozed -> state.token
            is Occurrence.Starting -> state.token
            is Occurrence.Ringing -> state.token
            is Occurrence.Finished -> state.token
        }
        val eventToken = when (event) {
            is OccurrenceEvent.Fire -> event.token
            is OccurrenceEvent.Ready -> event.token
            is OccurrenceEvent.SnoozeCommitted -> event.token
            is OccurrenceEvent.Dismiss -> event.token
            is OccurrenceEvent.Expire -> event.token
            is OccurrenceEvent.Fail -> event.token
        }
        if (token != eventToken || state is Occurrence.Finished) return OccurrenceStep(state)
        return when (event) {
            is OccurrenceEvent.Fire -> {
                val due = when (state) {
                    is Occurrence.Armed -> state.due
                    is Occurrence.Snoozed -> state.due
                    else -> return OccurrenceStep(state)
                }
                require(event.duration > 0)
                OccurrenceStep(Occurrence.Starting(token, due, Math.addExact(event.elapsed, event.duration)), listOf(OccurrenceEffect.START, OccurrenceEffect.CHANGED))
            }
            is OccurrenceEvent.Ready -> if (state is Occurrence.Starting) {
                if (event.elapsed >= state.deadline) finished(token, Outcome.MISSED, OccurrenceEffect.MISSED)
                else OccurrenceStep(Occurrence.Ringing(token, state.due, state.deadline), listOf(OccurrenceEffect.CHANGED))
            } else OccurrenceStep(state)
            is OccurrenceEvent.SnoozeCommitted -> if (state is Occurrence.Starting || state is Occurrence.Ringing) {
                require(event.replacement.isNotEmpty() && event.replacement != token)
                OccurrenceStep(Occurrence.Snoozed(event.replacement, event.due), listOf(OccurrenceEffect.CHANGED))
            } else OccurrenceStep(state)
            is OccurrenceEvent.Dismiss -> if (state is Occurrence.Starting || state is Occurrence.Ringing) {
                finished(token, Outcome.DISMISSED, OccurrenceEffect.CHANGED)
            } else OccurrenceStep(state)
            is OccurrenceEvent.Expire -> {
                val deadline = when (state) {
                    is Occurrence.Starting -> state.deadline
                    is Occurrence.Ringing -> state.deadline
                    else -> return OccurrenceStep(state)
                }
                if (event.elapsed >= deadline) finished(token, Outcome.MISSED, OccurrenceEffect.MISSED) else OccurrenceStep(state)
            }
            is OccurrenceEvent.Fail -> if (state is Occurrence.Starting || state is Occurrence.Ringing) {
                finished(token, Outcome.FAILED, OccurrenceEffect.FAILED)
            } else OccurrenceStep(state)
        }
    }

    private fun finished(token: String, outcome: Outcome, effect: OccurrenceEffect): OccurrenceStep =
        OccurrenceStep(Occurrence.Finished(token, outcome), if (effect == OccurrenceEffect.CHANGED) listOf(effect) else listOf(effect, OccurrenceEffect.CHANGED))
}
