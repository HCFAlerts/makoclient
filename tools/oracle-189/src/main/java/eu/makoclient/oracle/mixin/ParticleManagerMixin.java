package eu.makoclient.oracle.mixin;

import eu.makoclient.oracle.ParticleProbe;
import eu.makoclient.oracle.Oracle;
import net.minecraft.client.particle.Particle;
import net.minecraft.client.particle.ParticleManager;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(ParticleManager.class)
public abstract class ParticleManagerMixin {
	@Inject(method = "addParticle(Lnet/minecraft/client/particle/Particle;)V", at = @At("HEAD"))
	private void makoOracleParticle(Particle particle, CallbackInfo ci) {
		ParticleProbe.added(particle);
		Oracle.get().addedHitParticle(particle);
	}
}
