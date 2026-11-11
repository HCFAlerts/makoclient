package eu.makoclient.oracle.mixin;

import eu.makoclient.oracle.Oracle;
import net.minecraft.client.network.ClientPlayNetworkHandler;
import net.minecraft.network.Packet;
import net.minecraft.network.packet.s2c.play.EntityStatusS2CPacket;
import net.minecraft.network.packet.s2c.play.HealthUpdateS2CPacket;
import net.minecraft.network.packet.s2c.play.PlaySoundIdS2CPacket;
import net.minecraft.network.packet.s2c.play.ScreenHandlerSlotUpdateS2CPacket;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(ClientPlayNetworkHandler.class)
public abstract class ClientPlayNetworkHandlerMixin {
	@Inject(method = "sendPacket", at = @At("HEAD"))
	private void makoOracleSent(Packet<?> packet, CallbackInfo ci) {
		Oracle.get().sent(packet);
	}

	@Inject(method = "onScreenHandlerSlotUpdate", at = @At("HEAD"))
	private void makoOracleSlot(ScreenHandlerSlotUpdateS2CPacket packet, CallbackInfo ci) {
		Oracle.get().receivedSlot(packet);
	}

	@Inject(method = "onEntityStatus", at = @At("HEAD"))
	private void makoOracleStatus(EntityStatusS2CPacket packet, CallbackInfo ci) {
		Oracle.get().receivedStatus(packet);
	}

	@Inject(method = "onPlaySound", at = @At("HEAD"))
	private void makoOracleSoundStart(PlaySoundIdS2CPacket packet, CallbackInfo ci) {
		Oracle.get().soundPacket(true);
	}

	@Inject(method = "onPlaySound", at = @At("RETURN"))
	private void makoOracleSoundEnd(PlaySoundIdS2CPacket packet, CallbackInfo ci) {
		Oracle.get().soundPacket(false);
	}

	@Inject(method = "onHealthUpdate", at = @At("HEAD"))
	private void makoOracleHealth(HealthUpdateS2CPacket packet, CallbackInfo ci) {
		Oracle.get().receivedHealth(packet);
	}
}
