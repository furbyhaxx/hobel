package dev.hobel.alarms

import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId

internal sealed class AlarmWhen {
    data class At(val millis: Long) : AlarmWhen()
    data class After(val millis: Long) : AlarmWhen()
    data class Once(val hour: Int, val minute: Int) : AlarmWhen()
    data class Daily(val hour: Int, val minute: Int) : AlarmWhen()
    data class Weekly(val hour: Int, val minute: Int, val days: Int) : AlarmWhen()
}

internal data class AlarmTimePoint(val wall: Long, val elapsed: Long, val boot: String)
internal data class AlarmDue(val wall: Long, val elapsed: Long?, val boot: String?, val civil: LocalDate?)

internal object AlarmTime {
    const val GRACE = 300_000L

    fun recoverable(wall: Long, now: Long, recovered: Boolean) =
        !recovered && wall <= now && now - wall <= GRACE

    fun next(rule: AlarmWhen, now: AlarmTimePoint, zone: ZoneId, consumed: LocalDate? = null): AlarmDue {
        return when (rule) {
            is AlarmWhen.At -> {
                require(rule.millis > now.wall) { "instant must be in the future" }
                AlarmDue(rule.millis, null, null, null)
            }
            is AlarmWhen.After -> {
                require(rule.millis > 0) { "duration must be positive" }
                AlarmDue(Math.addExact(now.wall, rule.millis), Math.addExact(now.elapsed, rule.millis), now.boot, null)
            }
            is AlarmWhen.Once -> civil(rule.hour, rule.minute, 127, now, zone, consumed)
            is AlarmWhen.Daily -> civil(rule.hour, rule.minute, 127, now, zone, consumed)
            is AlarmWhen.Weekly -> {
                require(rule.days in 1..127) { "weekdays must be nonempty" }
                civil(rule.hour, rule.minute, rule.days, now, zone, consumed)
            }
        }
    }

    fun wallFor(due: AlarmDue, now: AlarmTimePoint): Long {
        if (due.elapsed == null || due.boot != now.boot) return due.wall
        return Math.addExact(now.wall, Math.subtractExact(due.elapsed, now.elapsed))
    }

    private fun civil(hour: Int, minute: Int, days: Int, now: AlarmTimePoint, zone: ZoneId, consumed: LocalDate?): AlarmDue {
        require(hour in 0..23 && minute in 0..59) { "invalid civil time" }
        val time = LocalTime.of(hour, minute)
        var date = Instant.ofEpochMilli(now.wall).atZone(zone).toLocalDate()
        if (consumed != null && !date.isAfter(consumed)) date = consumed.plusDays(1)
        repeat(8) {
            val bit = 1 shl (date.dayOfWeek.value - 1)
            val millis = date.atTime(time).atZone(zone).toInstant().toEpochMilli()
            if (days and bit != 0 && millis > now.wall) return AlarmDue(millis, null, null, date)
            date = date.plusDays(1)
        }
        error("no matching weekday")
    }
}
