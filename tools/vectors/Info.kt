package com.shilapi.xcertplay.airplay

import com.google.gson.Gson
import java.io.File

private data class InfoConfig(val name: String, val config: AirPlayConfig)

fun Vectors.info() {
    val icon = AirPlayIcon(1, 1, File("info-icon.png").readBytes())
    val configs = File("info-configs.json").reader(Charsets.UTF_8).use { reader ->
        Gson().fromJson(reader, Array<InfoConfig>::class.java)
    }
    write("info", configs.map { (name, config) ->
        val info = ChairPlayInfoPlist.build(config.copy(icons = listOf(icon)))
        Case(name, mapOf("config" to config), mapOf("encoded" to BplistCodec.encode(info)))
    })
}
